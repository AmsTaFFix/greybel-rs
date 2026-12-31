use greybel_source_map::SourceMap;
use greyhack_behaviour::{
    FileData, FileKind, Import, MAX_IMPORTED_CODE, Permission, PermissionSet, inline_imports,
    parse_import_paths, path,
};
use greyhack_world_core::{ComputerId, NodeDraft, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportFailure {
    RelativePath(String),
    MissingFile(String),
    DuplicateImport(String),
    OversizedSource,
    BinaryFile(String),
    NoImportPermission(String),
    Unreadable(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuildFailure {
    ComputerUnavailable,
    MissingSource(String),
    MissingFolder(String),
    UnreadableSource(String),
    BinarySource(String),
    UnwritableFolder(String),
    InvalidExtension(String),
    EmptySource,
    Import(ImportFailure),
    UnclosedImport,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuiltSource {
    pub source: String,
    pub name: String,
    pub source_map: SourceMap,
}

impl BuildService {
    pub async fn build_source(
        &self,
        (computer, user): (ComputerId, &str),
        (session_computer, session_user): (ComputerId, &str),
        source: &str,
        folder: &str,
    ) -> Result<std::result::Result<BuiltSource, BuildFailure>> {
        if self
            .networks
            .topology
            .find_computer(computer)
            .await?
            .is_none()
        {
            return Ok(Err(BuildFailure::ComputerUnavailable));
        }

        let (code, name) = match self
            .read_source_code(computer, user, source, folder)
            .await?
        {
            Ok(code) => code,
            Err(failure) => return Ok(Err(failure)),
        };
        let session_computer = self
            .networks
            .topology
            .find_computer(session_computer)
            .await?
            .map(|computer| computer.id);

        Ok(
            match self
                .expand_imports(session_computer, session_user, code)
                .await?
            {
                Ok((source, source_map)) => Ok(BuiltSource {
                    source,
                    name,
                    source_map,
                }),
                Err(failure) => Err(failure),
            },
        )
    }

    pub async fn write_binary(
        &self,
        computer: ComputerId,
        user: &str,
        folder: &str,
        name: &str,
        (source, allow_import, source_map): (&str, bool, SourceMap),
    ) -> Result<std::result::Result<(), BuildFailure>> {
        if self
            .networks
            .topology
            .find_computer(computer)
            .await?
            .is_none()
        {
            return Ok(Err(BuildFailure::ComputerUnavailable));
        }

        let Some(folder_node) = self
            .files
            .lookup
            .find_folder(computer, folder, true)
            .await?
        else {
            return Ok(Err(BuildFailure::MissingFolder(folder.to_owned())));
        };
        let account = self.computers.users.find_user(computer, user).await?;

        if !self
            .files
            .permissions
            .can_modify_contents(&folder_node, account.as_ref())
            .await?
        {
            return Ok(Err(BuildFailure::UnwritableFolder(folder.to_owned())));
        }

        let mut data = FileData::from_binary_source(source);

        data.allow_import = allow_import;
        data.source_map = source_map;
        self.generator
            .add_full_node(
                &folder_node,
                &NodeDraft::new_file(name, user, PermissionSet::from_folder_flag(false), data),
            )
            .await?;

        Ok(Ok(()))
    }

    pub async fn scp(
        &self,
        source_host: (ComputerId, &str),
        target_host: Option<(ComputerId, &str)>,
        source: &str,
        destination: &str,
        upload: bool,
    ) -> Result<std::result::Result<bool, greyhack_world_core::FileFailure>> {
        let default_user;
        let target_host = match target_host {
            Some(target_host) => target_host,
            None => {
                let player = self.world.player();

                default_user = self
                    .computers
                    .users
                    .list_users(player)
                    .await?
                    .get(1)
                    .map_or_else(
                        || greyhack_behaviour::ROOT_USER.to_owned(),
                        |user| user.name.clone(),
                    );

                (player, default_user.as_str())
            }
        };
        let (source_host, target_host) = if upload {
            (target_host, source_host)
        } else {
            (source_host, target_host)
        };

        Ok(self
            .files
            .changes
            .copy_between(source_host, source, target_host, destination)
            .await?
            .map(|report| report.partial))
    }
}

impl BuildService {
    pub async fn read_source_code(
        &self,
        computer: ComputerId,
        user: &str,
        source: &str,
        folder: &str,
    ) -> Result<std::result::Result<(String, String), BuildFailure>> {
        let account = self.computers.users.find_user(computer, user).await?;
        let Some(source_node) = self.files.lookup.find_file(computer, source, true).await? else {
            return Ok(Err(BuildFailure::MissingSource(source.to_owned())));
        };
        let Some(folder_node) = self
            .files
            .lookup
            .find_folder(computer, folder, true)
            .await?
        else {
            return Ok(Err(BuildFailure::MissingFolder(folder.to_owned())));
        };

        if !self
            .files
            .permissions
            .has_node_permission(&source_node, Permission::Read, account.as_ref())
            .await?
        {
            return Ok(Err(BuildFailure::UnreadableSource(source.to_owned())));
        }

        let Some(data) = source_node.data() else {
            return Ok(Err(BuildFailure::MissingSource(source.to_owned())));
        };

        if data.is_binary() {
            return Ok(Err(BuildFailure::BinarySource(
                source_node.name().to_owned(),
            )));
        }

        if !self
            .files
            .permissions
            .can_modify_contents(&folder_node, account.as_ref())
            .await?
        {
            return Ok(Err(BuildFailure::UnwritableFolder(folder.to_owned())));
        }

        let Some(name) = path::binary_name(source_node.name()) else {
            return Ok(Err(BuildFailure::InvalidExtension(
                source_node.name().to_owned(),
            )));
        };

        if data.content.is_empty() {
            return Ok(Err(BuildFailure::EmptySource));
        }

        Ok(Ok((data.content.clone(), name.to_owned())))
    }

    pub async fn expand_imports(
        &self,
        computer: Option<ComputerId>,
        user: &str,
        code: String,
    ) -> Result<std::result::Result<(String, SourceMap), BuildFailure>> {
        let Ok(paths) = parse_import_paths(&code) else {
            return Ok(Err(BuildFailure::UnclosedImport));
        };
        let mut imports: Vec<Import> = Vec::with_capacity(paths.len());

        for import_path in paths {
            if !import_path.starts_with('/') {
                return Ok(Err(BuildFailure::Import(ImportFailure::RelativePath(
                    import_path,
                ))));
            }

            let content = match self.read_import(computer, user, &import_path).await? {
                Ok(Some(content)) => content,
                Ok(None) => {
                    return Ok(Err(BuildFailure::Import(ImportFailure::MissingFile(
                        import_path,
                    ))));
                }
                Err(failure) => return Ok(Err(BuildFailure::Import(failure))),
            };

            if imports.iter().any(|import| import.path == import_path) {
                return Ok(Err(BuildFailure::Import(ImportFailure::DuplicateImport(
                    import_path,
                ))));
            }

            let lines = u32::try_from(content.matches('\n').count() + 1).unwrap_or(u32::MAX);

            imports.push(Import {
                source_map: SourceMap::from_source(path::file_name(&import_path), lines),
                path: import_path,
                code: content,
            });
        }

        if imports.is_empty() {
            return Ok(Ok((code, SourceMap::default())));
        }

        let lines = u32::try_from(code.matches('\n').count() + 1).unwrap_or(u32::MAX);

        Ok(inline_imports(
            code,
            SourceMap::from_source("", lines),
            &imports,
            Some(MAX_IMPORTED_CODE),
        )
        .map_err(|_| BuildFailure::Import(ImportFailure::OversizedSource)))
    }

    pub async fn read_import(
        &self,
        computer: Option<ComputerId>,
        user: &str,
        file_path: &str,
    ) -> Result<std::result::Result<Option<String>, ImportFailure>> {
        let Some(computer) = computer else {
            return Ok(Ok(None));
        };
        let Some(node) = self
            .files
            .lookup
            .find_file(computer, file_path, true)
            .await?
        else {
            return Ok(Ok(None));
        };
        let Some(data) = node.data() else {
            return Ok(Ok(None));
        };

        if data.is_binary() {
            if data.kind != FileKind::Program {
                return Ok(Err(ImportFailure::BinaryFile(file_path.to_owned())));
            }

            if !data.allow_import {
                return Ok(Err(ImportFailure::NoImportPermission(file_path.to_owned())));
            }
        }

        if !self
            .files
            .permissions
            .has_user_permission(computer, user, &node, Permission::Read)
            .await?
        {
            return Ok(Err(ImportFailure::Unreadable(file_path.to_owned())));
        }

        Ok(Ok(Some(data.content.clone())))
    }
}

pub struct BuildService {
    pub(crate) world: greyhack_world_core::WorldRef,
    pub(crate) computers: greyhack_world_modules::Dep<greyhack_world_core::ComputerService>,
    pub(crate) files: greyhack_world_modules::Dep<greyhack_world_core::FileSystemService>,
    pub(crate) networks: greyhack_world_modules::Dep<greyhack_world_core::NetworkService>,
    pub(crate) generator: greyhack_world_modules::Dep<greyhack_world_libraries::LibraryFileService>,
}

impl BuildService {
    pub(crate) fn new(
        world: &greyhack_world_core::WorldRef,
        computers: greyhack_world_modules::Dep<greyhack_world_core::ComputerService>,
        files: greyhack_world_modules::Dep<greyhack_world_core::FileSystemService>,
        networks: greyhack_world_modules::Dep<greyhack_world_core::NetworkService>,
        generator: greyhack_world_modules::Dep<greyhack_world_libraries::LibraryFileService>,
    ) -> Self {
        Self {
            world: world.clone(),
            computers,
            files,
            networks,
            generator,
        }
    }
}
