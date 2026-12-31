mod index;
mod server;

use std::fmt::Write as _;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use duplex_scheduler::Clock;
use greybel_data_manager::DataManager;
use greyhack_world::{PlayerOptions, World, WorldDatabase};
use greyhack_world_core::{Database, WorldError};
use greyhack_world_operations::WorldServer;
use sha2::{Digest, Sha256};

use self::index::{SavedWorld, WorldFormat, WorldIndex};
pub(crate) use self::server::WorldStoreServer;
use crate::bindings::world_list::WorldListEntry;

const INDEX: &str = "worlds.json";

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("{}: {source}", path.display())]
    File {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("another world server uses the saved world of seed \"{seed}\"")]
    Busy { seed: String },
    #[error("the saved world of seed \"{seed}\" is from a newer Greybel version")]
    Newer { seed: String },
    #[error("{0}")]
    World(#[from] WorldError),
}

enum Compatibility {
    Same,
    Migratable,
    /// The database can't migrate different tables at the same domain versions.
    TableMismatch,
    Newer,
}

impl WorldFormat {
    /// Fingerprints of schema statements in earlier releases; remove an entry when its statement changes.
    const RELEASE_SCHEMAS: [&str; 0] = [];

    fn from_current_schema() -> Self {
        let schema = greyhack_world::build_world_schema();

        Self {
            versions: schema
                .domains()
                .iter()
                .map(|domain| (domain.name.to_owned(), domain.version))
                .collect(),
            schema: Self::hash_schema(&schema.sql()),
        }
    }

    fn hash_schema(sql: &str) -> String {
        Self::hash_text(&Self::normalize_sql(sql))
    }

    fn hash_text(text: &str) -> String {
        Sha256::digest(text.as_bytes())[..8]
            .iter()
            .fold(String::new(), |mut hash, byte| {
                let _ = write!(hash, "{byte:02x}");

                hash
            })
    }

    /// The statements without `--` comments, with one space for each run of whitespace and none beside `(`, `)`,
    /// `,` and `;`, so that comment and formatting edits don't change the fingerprint.
    fn normalize_sql(sql: &str) -> String {
        let is_punctuation = |character: char| matches!(character, '(' | ')' | ',' | ';');
        let mut text = String::with_capacity(sql.len());
        let mut has_whitespace = false;
        let mut characters = sql.chars().peekable();

        while let Some(character) = characters.next() {
            if character == '-' && characters.peek() == Some(&'-') {
                characters.find(|next| *next == '\n');
                has_whitespace = true;
            } else if character.is_whitespace() {
                has_whitespace = true;
            } else {
                if has_whitespace
                    && !text.is_empty()
                    && !is_punctuation(character)
                    && !text.ends_with(is_punctuation)
                {
                    text.push(' ');
                }

                has_whitespace = false;
                text.push(character);

                if character == '\'' {
                    for next in characters.by_ref() {
                        text.push(next);

                        if next == '\'' {
                            break;
                        }
                    }
                }
            }
        }

        text
    }

    fn compare(&self, entry_format: Option<&Self>) -> Compatibility {
        let Some(entry_format) = entry_format else {
            return Compatibility::Migratable;
        };

        if entry_format == self
            || (entry_format.versions == self.versions
                && Self::RELEASE_SCHEMAS.contains(&entry_format.schema.as_str()))
        {
            return Compatibility::Same;
        }

        let newer = entry_format.versions.iter().any(|(domain, version)| {
            self.versions
                .get(domain)
                .is_none_or(|current| version > current)
        });

        if newer {
            Compatibility::Newer
        } else if entry_format.versions == self.versions {
            Compatibility::TableMismatch
        } else {
            Compatibility::Migratable
        }
    }
}

pub(crate) struct WorldStore {
    folder: PathBuf,
}

/// Other servers can't open the world while this one has the lock.
pub(crate) struct WorldSession {
    pub server: WorldServer,
    pub lock: File,
}

impl WorldStore {
    pub(crate) fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    pub(crate) fn resolve_default_folder() -> Option<PathBuf> {
        DataManager::locate().map(|manager| manager.worlds_folder())
    }

    pub(crate) fn list(&self) -> Result<Vec<WorldListEntry>, StoreError> {
        self.read_index()
            .worlds
            .into_iter()
            .map(|(seed, record)| self.describe(seed, record))
            .collect()
    }

    pub(crate) fn delete(&self, seed: &str) -> Result<Option<WorldListEntry>, StoreError> {
        self.create_folder()?;

        let _lock = self.lock(seed)?;

        self.change_index(|index| {
            let Some(record) = index.worlds.remove(seed) else {
                return Ok(None);
            };
            let world = self.describe(seed.to_owned(), record.clone())?;

            for extension in ["", "-wal", "-shm"] {
                let mut name = record.file.clone();

                name.push_str(extension);

                let path = self.folder.join(name);

                match fs::remove_file(&path) {
                    Ok(()) => {}
                    Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                    Err(source) => return Err(StoreError::File { path, source }),
                }
            }

            Ok(Some(world))
        })
    }

    fn describe(&self, seed: String, record: SavedWorld) -> Result<WorldListEntry, StoreError> {
        let path = self.folder.join(&record.file);
        let (size, is_present) = match fs::metadata(&path) {
            Ok(metadata) => (metadata.len(), true),
            Err(error) if error.kind() == io::ErrorKind::NotFound => (0, false),
            Err(source) => return Err(StoreError::File { path, source }),
        };

        Ok(WorldListEntry {
            seed,
            file: record.file,
            size,
            created: record.created,
            last_used: record.last_used,
            is_readable: is_present
                && matches!(
                    WorldFormat::from_current_schema().compare(record.format.as_ref()),
                    Compatibility::Same
                ),
        })
    }

    /// Worlds that fail to migrate or load are renamed `.outdated`/`.unreadable` and regenerated; newer
    /// layouts are left unmodified.
    pub(crate) async fn open(
        &self,
        seed: &str,
        clock: Rc<dyn Clock>,
    ) -> Result<WorldSession, StoreError> {
        self.create_folder()?;

        let lock = self.lock(seed)?;
        let current = WorldFormat::from_current_schema();
        let record = self.change_index(|index| {
            let Some(record) = index.worlds.get_mut(seed) else {
                return Ok(None);
            };

            record.last_used = Self::read_unix_seconds();

            Ok(Some(record.clone()))
        })?;

        if let Some(record) = record {
            let path = self.folder.join(&record.file);

            self.remove_stale(seed, &record.file);

            if path.exists() {
                match current.compare(record.format.as_ref()) {
                    Compatibility::Newer => {
                        return Err(StoreError::Newer {
                            seed: seed.to_owned(),
                        });
                    }
                    Compatibility::TableMismatch => {
                        Self::set_aside(
                            &path,
                            "outdated",
                            "this Greybel version stores worlds differently",
                        )?;
                    }
                    Compatibility::Same | Compatibility::Migratable => {
                        match Self::load(&path, Rc::clone(&clock)).await {
                            Ok(server) => {
                                if record.format.as_ref() != Some(&current) {
                                    self.record(seed, &record.file, record.created, &current)?;
                                }

                                return Ok(WorldSession { server, lock });
                            }
                            Err(error) => Self::set_aside(&path, "unreadable", &error.to_string())?,
                        }
                    }
                }
            }
        }

        let server = self.regenerate(seed, clock).await?;

        Ok(WorldSession { server, lock })
    }

    /// Call with the seed's lock; the old file is removed once no server has it open.
    pub(crate) async fn regenerate(
        &self,
        seed: &str,
        clock: Rc<dyn Clock>,
    ) -> Result<WorldServer, StoreError> {
        let file = Self::create_file_name(seed);
        let server = Self::generate(seed, &self.folder.join(&file), clock).await?;

        self.record(
            seed,
            &file,
            Self::read_unix_seconds(),
            &WorldFormat::from_current_schema(),
        )?;

        Ok(server)
    }

    fn record(
        &self,
        seed: &str,
        file: &str,
        creation: u32,
        format: &WorldFormat,
    ) -> Result<(), StoreError> {
        self.change_index(|index| {
            index.worlds.insert(
                seed.to_owned(),
                SavedWorld {
                    file: file.to_owned(),
                    created: creation,
                    last_used: Self::read_unix_seconds(),
                    format: Some(format.clone()),
                },
            );

            Ok(())
        })
    }

    fn set_aside(path: &Path, suffix: &str, reason: &str) -> Result<(), StoreError> {
        let mut target = path.as_os_str().to_owned();

        target.push(format!(".{suffix}"));
        eprintln!(
            "the saved world {} is stored as {} and generated again: {reason}",
            path.display(),
            Path::new(&target).display()
        );

        for extension in ["", "-wal", "-shm"] {
            let mut from = path.as_os_str().to_owned();
            let mut to = from.clone();

            from.push(extension);
            to.push(extension);
            to.push(format!(".{suffix}"));

            if Path::new(&from).exists() {
                fs::rename(&from, &to).map_err(|source| StoreError::File {
                    path: from.into(),
                    source,
                })?;
            }
        }

        Ok(())
    }

    pub(crate) fn remove_stale(&self, seed: &str, file: &str) {
        let prefix = format!("{}.", Self::create_key(seed));
        let Ok(directory_entries) = fs::read_dir(&self.folder) else {
            return;
        };

        for directory_entry in directory_entries.flatten() {
            let name = directory_entry.file_name().to_string_lossy().into_owned();

            if name.starts_with(&prefix)
                && name.contains(".db")
                && !name.ends_with(".unreadable")
                && !name.ends_with(".outdated")
                && !name.starts_with(file)
            {
                let _ = fs::remove_file(directory_entry.path());
            }
        }
    }

    pub(crate) fn find_file(&self, seed: &str) -> Option<String> {
        self.read_index()
            .worlds
            .get(seed)
            .map(|record| record.file.clone())
    }

    async fn load(path: &Path, clock: Rc<dyn Clock>) -> Result<WorldServer, WorldError> {
        let database = Database::open(&path.to_string_lossy()).await?;

        WorldServer::open(database, clock).await
    }

    async fn generate(
        seed: &str,
        path: &Path,
        clock: Rc<dyn Clock>,
    ) -> Result<WorldServer, WorldError> {
        let world = World::from_seed(seed, &PlayerOptions::default()).await?;
        let database = Database::open(&path.to_string_lossy()).await?;

        WorldServer::with_database(world, database, clock).await
    }

    fn create_folder(&self) -> Result<(), StoreError> {
        fs::create_dir_all(&self.folder).map_err(|source| StoreError::File {
            path: self.folder.clone(),
            source,
        })
    }

    /// The lock is per-process.
    fn lock(&self, seed: &str) -> Result<File, StoreError> {
        let path = self.folder.join(format!("{}.lock", Self::create_key(seed)));
        let file = Self::open_lock(&path)?;

        match file.try_lock() {
            Ok(()) => Ok(file),
            Err(fs::TryLockError::WouldBlock) => Err(StoreError::Busy {
                seed: seed.to_owned(),
            }),
            Err(fs::TryLockError::Error(source)) => Err(StoreError::File { path, source }),
        }
    }

    fn change_index<T>(
        &self,
        change: impl FnOnce(&mut WorldIndex) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        let lock_path = self.folder.join(format!("{INDEX}.lock"));
        let lock = Self::open_lock(&lock_path)?;

        lock.lock().map_err(|source| StoreError::File {
            path: lock_path,
            source,
        })?;

        let mut index = self.read_index();
        let value = change(&mut index)?;
        let path = self.folder.join(INDEX);
        let draft = self.folder.join(format!("{INDEX}.draft"));

        fs::write(&draft, index.to_json() + "\n")
            .and_then(|()| fs::rename(&draft, &path))
            .map_err(|source| StoreError::File { path, source })?;

        Ok(value)
    }

    fn read_index(&self) -> WorldIndex {
        let path = self.folder.join(INDEX);
        let Ok(text) = fs::read_to_string(&path) else {
            return WorldIndex::default();
        };

        WorldIndex::read(&text).unwrap_or_else(|error| {
            eprintln!(
                "{} can't be read and is stored with an .unreadable suffix: {error}",
                path.display()
            );

            let _ = fs::rename(&path, path.with_extension("json.unreadable"));

            WorldIndex::default()
        })
    }

    fn open_lock(path: &Path) -> Result<File, StoreError> {
        OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path)
            .map_err(|source| StoreError::File {
                path: path.to_owned(),
                source,
            })
    }

    fn create_file_name(seed: &str) -> String {
        let millis = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |time| time.as_millis());

        format!("{}.{millis}.db", Self::create_key(seed))
    }

    fn create_key(seed: &str) -> String {
        let readable: String = seed
            .chars()
            .filter(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_'))
            .take(32)
            .collect();
        let hash = Sha256::digest(seed.as_bytes());

        format!(
            "{readable}-{:02x}{:02x}{:02x}{:02x}",
            hash[0], hash[1], hash[2], hash[3]
        )
    }

    /// `worlds.json` writes Unix seconds as a u32 until 2106.
    fn read_unix_seconds() -> u32 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |time| u32::try_from(time.as_secs()).unwrap_or(u32::MAX))
    }
}

#[cfg(test)]
mod tests {
    use duplex_scheduler::TokioScheduler;

    use super::*;

    fn create_store(name: &str) -> WorldStore {
        let folder = std::env::temp_dir().join(format!(
            "greyhack-world-host-store-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&folder);
        let store = WorldStore::new(folder);

        store.create_folder().expect("the worlds folder is created");

        store
    }

    #[test]
    fn should_list_world_records_and_refuse_deletion_with_a_lock() {
        let store = create_store("locked");
        let seed = "a seed";
        let file = "world.db";
        let current = WorldFormat::from_current_schema();

        store
            .record(seed, file, 12, &current)
            .expect("the index is written");
        fs::write(store.folder.join(file), b"database").expect("the database is written");

        let worlds = store.list().expect("the saved worlds are listed");

        assert_eq!(worlds.len(), 1);
        assert_eq!(worlds[0].seed, seed);
        assert_eq!(worlds[0].file, file);
        assert_eq!(worlds[0].size, 8);
        assert_eq!(worlds[0].created, 12);
        assert!(worlds[0].is_readable);

        let lock = store.lock(seed).expect("the world lock is acquired");

        assert!(matches!(
            store.delete(seed),
            Err(StoreError::Busy { seed: busy }) if busy == seed
        ));
        drop(lock);
        assert_eq!(
            store
                .delete(seed)
                .expect("the saved world is deleted")
                .map(|world| world.seed),
            Some(seed.to_owned())
        );
        assert!(!store.folder.join(file).exists());
        assert!(store.list().expect("the empty list is read").is_empty());

        let _ = fs::remove_dir_all(&store.folder);
    }

    const RELEASE_SQL: &str = include_str!("../../tests/fixtures/world-schema-greybel-0.2.0.sql");

    fn open_world(store: &WorldStore, seed: &str) -> WorldSession {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a runtime");

        tokio::task::LocalSet::new()
            .block_on(&runtime, store.open(seed, Rc::new(TokioScheduler::new())))
            .expect("the world opens")
    }

    /// Greybel 0.2.0 has version 1 of every domain and fingerprints the text of its statements.
    fn create_release_format(current: &WorldFormat) -> WorldFormat {
        WorldFormat {
            versions: current
                .versions
                .keys()
                .map(|domain| (domain.clone(), 1))
                .collect(),
            schema: WorldFormat::hash_text(RELEASE_SQL),
        }
    }

    #[test]
    fn should_migrate_a_world_of_the_released_schema() {
        let current = WorldFormat::from_current_schema();
        let release = create_release_format(&current);

        assert_eq!(release.schema, "e995df0fafe732dd");
        assert_ne!(release.schema, current.schema);
        assert!(matches!(
            current.compare(Some(&release)),
            Compatibility::Migratable
        ));
    }

    #[test]
    fn should_ignore_comments_and_formatting_in_the_fingerprint() {
        assert_eq!(
            WorldFormat::hash_schema(
                "CREATE TABLE a (b TEXT DEFAULT '--' , c INTEGER); -- the port's owner\n"
            ),
            WorldFormat::hash_schema(
                "CREATE TABLE a(\n    -- its version\n    b TEXT DEFAULT '--',\n    c INTEGER\n);"
            )
        );
        assert_ne!(
            WorldFormat::hash_schema("CREATE TABLE a (b TEXT DEFAULT '-- x');"),
            WorldFormat::hash_schema("CREATE TABLE a (b TEXT DEFAULT '--');")
        );
    }

    #[test]
    fn should_report_a_table_mismatch_for_a_changed_statement() {
        let current = WorldFormat::from_current_schema();
        let sql_with_extra_table =
            format!("{RELEASE_SQL}CREATE TABLE IF NOT EXISTS extra (id INTEGER);");
        let extra_table_format = WorldFormat {
            versions: current.versions.clone(),
            schema: WorldFormat::hash_schema(&sql_with_extra_table),
        };

        assert!(matches!(
            current.compare(Some(&extra_table_format)),
            Compatibility::TableMismatch
        ));
    }

    #[test]
    fn should_open_a_world_recorded_with_the_released_format() {
        let store = create_store("released");
        let seed = "released";
        let current = WorldFormat::from_current_schema();
        let file = {
            let world = open_world(&store, seed);

            drop(world);

            store.find_file(seed).expect("the world is recorded")
        };

        store
            .change_index(|index| {
                let record = index.worlds.get_mut(seed).expect("the world record");

                record.format = Some(create_release_format(&current));

                Ok(())
            })
            .expect("the index is written");

        drop(open_world(&store, seed));

        let record = store
            .read_index()
            .worlds
            .remove(seed)
            .expect("the world record");
        let is_set_aside = fs::read_dir(&store.folder)
            .expect("the worlds folder")
            .flatten()
            .any(|entry| entry.file_name().to_string_lossy().ends_with(".outdated"));

        assert!(!is_set_aside);
        assert_eq!(record.file, file);
        assert_eq!(record.format, Some(current));

        let _ = fs::remove_dir_all(&store.folder);
    }

    #[test]
    fn should_delete_an_index_entry_whose_database_file_is_absent() {
        let store = create_store("absent");
        let current = WorldFormat::from_current_schema();

        store
            .record("absent", "absent.db", 1, &current)
            .expect("the index is written");

        let worlds = store.list().expect("the saved worlds are listed");

        assert_eq!(worlds.len(), 1);
        assert_eq!(worlds[0].size, 0);
        assert!(!worlds[0].is_readable);
        assert!(
            store
                .delete("absent")
                .expect("the index entry is deleted")
                .is_some()
        );
        assert!(store.list().expect("the empty list is read").is_empty());

        let _ = fs::remove_dir_all(&store.folder);
    }
}
