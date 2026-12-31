use std::cmp::Ordering;

use greyhack_behaviour::{LibraryKind, compare_versions};
use greyhack_world_storage::sql::{Code, execute, fetch_all, fetch_value, insert};
use turso::params;

use super::Database;
use crate::{Library, LibraryId, Result};

pub struct LibraryIdentityRepository {
    db: Database,
}

impl LibraryIdentityRepository {
    pub(crate) fn new(db: Database) -> Self {
        Self { db }
    }

    pub async fn find_library_identity(&self, id: LibraryId) -> Result<Option<Library>> {
        let head: Option<(Code<LibraryKind>, String)> = fetch_all(
            &self.db.connection(),
            "SELECT kind, version FROM libraries WHERE id = ?1",
            params![id.0],
        )
        .await?
        .into_iter()
        .next();

        Ok(head.map(|(Code(kind), version)| Library { kind, version }))
    }

    pub async fn find_library_of(
        &self,
        kind: LibraryKind,
        version: &str,
    ) -> Result<Option<LibraryId>> {
        Ok(fetch_value::<u32>(
            &self.db.connection(),
            "SELECT id FROM libraries WHERE kind = ?1 AND version = ?2",
            params![kind.code(), version],
        )
        .await?
        .map(LibraryId))
    }

    pub async fn find_latest_library(&self, kind: LibraryKind) -> Result<Option<LibraryId>> {
        Ok(fetch_value::<u32>(
            &self.db.connection(),
            "SELECT library_id FROM library_latest WHERE kind = ?1",
            params![kind.code()],
        )
        .await?
        .map(LibraryId))
    }

    /// Inserting does not change `lastLibs`.
    pub async fn resolve_library_identity_id(&self, library: &Library) -> Result<LibraryId> {
        match self.find_library_of(library.kind, &library.version).await? {
            Some(id) => Ok(id),
            None => {
                self.insert_library_head(library.kind, &library.version, false)
                    .await
            }
        }
    }

    pub async fn resolve_library_row(&self, kind: LibraryKind, version: &str) -> Result<LibraryId> {
        match self.find_library_of(kind, version).await? {
            Some(id) => {
                self.mark_latest(kind, version, id).await?;

                Ok(id)
            }
            None => self.insert_library_head(kind, version, true).await,
        }
    }

    async fn insert_library_head(
        &self,
        kind: LibraryKind,
        version: &str,
        update_latest: bool,
    ) -> Result<LibraryId> {
        let id = insert(
            &self.db.connection(),
            "INSERT INTO libraries (kind, version) VALUES (?1, ?2)",
            params![kind.code(), version],
        )
        .await?;
        let id = LibraryId(u32::try_from(id).expect("library ids fit u32"));

        if update_latest {
            self.mark_latest(kind, version, id).await?;
        }

        Ok(id)
    }

    async fn mark_latest(&self, kind: LibraryKind, version: &str, id: LibraryId) -> Result<()> {
        let latest: Option<String> = fetch_value(
            &self.db.connection(),
            "SELECT libraries.version FROM library_latest JOIN libraries ON libraries.id = library_latest.library_id \
             WHERE library_latest.kind = ?1",
            params![kind.code()],
        )
        .await?;

        if latest.is_none_or(|latest| compare_versions(version, &latest) == Ordering::Greater) {
            execute(
                &self.db.connection(),
                "INSERT INTO library_latest (kind, library_id) VALUES (?1, ?2) \
                 ON CONFLICT (kind) DO UPDATE SET library_id = ?2",
                params![kind.code(), id.0],
            )
            .await?;
        }

        Ok(())
    }
}
