use greyhack_behaviour::{
    DOWNLOADS_PATH, DeviceKind, FIRST_VERSION, FileData, LIBRARY_FOLDER, LibraryKind,
    PermissionSet, ROOT_USER, ServiceId, WEBSITE_PATH, is_device, path,
};
use greyhack_world_assets::{Script, content_file, ssh_decode, ssh_encode, website_default};
use greyhack_world_core::{ComputerId, LibraryId, LibraryVersionService, NodeDraft, Port, Result};

use crate::model::service_config::serialize_config;
use crate::{DEFAULT_DECODE_PATH, DEFAULT_ENCODE_PATH, RepositoryConfig, SshdConfig};

impl InstallService {
    pub async fn resolve_service_address(
        &self,
        computer: ComputerId,
        service: ServiceId,
    ) -> Result<String> {
        let local_ip = self
            .networks
            .topology
            .find_computer(computer)
            .await?
            .map(|computer| computer.local_ip)
            .unwrap_or_default();
        let port = self
            .computers
            .processes
            .list_ports(computer)
            .await?
            .into_iter()
            .find(|port| port.service == service)
            .map_or(service.default_port(), |port| port.number);

        Ok(format!("{local_ip}:{port}"))
    }

    pub async fn install_service(
        &self,
        computer: ComputerId,
        id: ServiceId,
        version: &str,
    ) -> Result<bool> {
        let domain = self.mail.mail_domain(computer).await?;

        if !self.computers.has_computer(computer).await? {
            return Ok(false);
        }

        self.configure(computer, id, &domain).await?;

        if !self.computers.processes.has_service(computer, id).await? {
            let library = self
                .files
                .resolve_library_row(id.library_kind(), version)
                .await?;

            self.computers
                .insert_port(
                    computer,
                    &Port {
                        number: id.default_port(),
                        service: id,
                        version: version.to_owned(),
                        closed: false,
                        visible: true,
                    },
                    library,
                )
                .await?;
        }

        Ok(true)
    }

    /// Grey Hack `Persona.ProcesaSmartphoneSec` uses the router node's library for `/lib`
    /// (`Computer.ConfigureServices`) and the port version (`LanPcInfo.AddService`).
    pub async fn install_smartphone_adb(&self, computer: ComputerId) -> Result<bool> {
        let Some(row) = self
            .networks
            .topology
            .find_computer(computer)
            .await?
            .filter(|computer| computer.kind == DeviceKind::Smartphone)
        else {
            return Ok(false);
        };
        let kind = ServiceId::Adb.library_kind();
        let library = match self
            .libraries
            .find_network_library(row.network, kind)
            .await?
        {
            Some(library) => library,
            None => self.files.resolve_library_row(kind, FIRST_VERSION).await?,
        };
        let Some(identity) = self.files.libraries.find_library_identity(library).await? else {
            return Ok(false);
        };

        if !self
            .install_service(computer, ServiceId::Adb, &identity.version)
            .await?
        {
            return Ok(false);
        }

        self.write_library(computer, kind, library).await?;

        Ok(true)
    }
}

impl InstallService {
    /// Grey Hack `Computer.AddGeneratedLibrary`.
    async fn write_library(
        &self,
        computer: ComputerId,
        kind: LibraryKind,
        library: LibraryId,
    ) -> Result<()> {
        let Some(folder) = self
            .files
            .changes
            .ensure_folder(computer, LIBRARY_FOLDER)
            .await?
        else {
            return Ok(());
        };
        let name = kind.file_name();

        if let Some(node) = self.files.lookup.find_child(&folder, &name).await? {
            self.files.changes.remove_node(&node).await?;
        }

        let permissions = if folder.permissions == PermissionSet::OPEN_FOLDER {
            PermissionSet::OPEN_FILE
        } else {
            PermissionSet::GROUP_READ_FILE
        };
        let mut node = NodeDraft::new_file(
            &name,
            ROOT_USER,
            permissions,
            FileData::from_library_size(FileData::calculate_binary_size(&name, true)),
        );

        node.library = Some(Box::new(library));
        self.files
            .changes
            .add_node_with(&folder, &node, async |id| Ok(*id))
            .await?;

        Ok(())
    }

    async fn configure_ssh(&self, computer: ComputerId, id: ServiceId) -> Result<()> {
        self.files
            .changes
            .write_file(
                computer,
                id.config_path(),
                FileData::from_text(&serialize_config(&SshdConfig::default())),
            )
            .await?;
        self.files
            .changes
            .write_file(
                computer,
                DEFAULT_ENCODE_PATH,
                FileData::from_text(ssh_encode()),
            )
            .await?;
        self.files
            .changes
            .write_file(
                computer,
                DEFAULT_DECODE_PATH,
                FileData::from_binary_source(ssh_decode()),
            )
            .await?;

        Ok(())
    }

    async fn configure_http(&self, computer: ComputerId, id: ServiceId) -> Result<()> {
        let kind = self
            .networks
            .topology
            .find_computer(computer)
            .await?
            .map(|computer| computer.kind);
        let is_router = kind.is_some_and(is_device);

        if !is_router {
            self.files
                .changes
                .write_file(
                    computer,
                    id.config_path(),
                    FileData::from_text(
                        r#"{
  "softwareDescription": {
    "myprogram": {
      "description": "Example description",
      "price": 0
    }
  }
}"#,
                    ),
                )
                .await?;
        }

        self.files
            .changes
            .ensure_folder(computer, DOWNLOADS_PATH)
            .await?;

        let website = match kind {
            _ if is_router => content_file("Router"),
            Some(DeviceKind::Camera) => content_file("cctv"),
            _ => website_default(),
        };

        if self
            .files
            .find_node_at(computer, WEBSITE_PATH)
            .await?
            .is_none()
        {
            self.files
                .changes
                .write_file(computer, WEBSITE_PATH, FileData::from_text(website))
                .await?;
        }

        Ok(())
    }

    async fn configure_repository(&self, computer: ComputerId, id: ServiceId) -> Result<()> {
        let packages = [
            (
                "helloworld",
                "Prints the words hello world on the screen.",
                "print(\"hello world!\")",
            ),
            (
                "heythere",
                "Prints the words hey there on the screen.",
                "print(\"hey there!\")",
            ),
        ];
        let config = RepositoryConfig {
            repo_sources: packages
                .iter()
                .map(|(name, description, _)| ((*name).to_owned(), (*description).to_owned()))
                .collect(),
            ..RepositoryConfig::default()
        };

        self.files
            .changes
            .write_file(
                computer,
                id.config_path(),
                FileData::from_text(&serialize_config(&config)),
            )
            .await?;

        for (name, _, source) in packages {
            self.files
                .changes
                .write_file(
                    computer,
                    &path::join(&config.path_repo, name),
                    FileData::from_binary_source(source),
                )
                .await?;
        }

        Ok(())
    }

    pub async fn configure(&self, computer: ComputerId, id: ServiceId, domain: &str) -> Result<()> {
        // Grey Hack `Computer.PreConfigServices`: daemons without a script are binaries named after their command.
        let daemon = id.daemon();
        let data = Script::find(daemon).map_or_else(
            || FileData {
                command_name: daemon.to_owned(),
                ..FileData::from_binary_size(FileData::calculate_binary_size(daemon, false))
            },
            |script| FileData::from_binary_source(script.source),
        );

        self.files
            .changes
            .write_file(computer, id.executable_path(), data)
            .await?;
        self.files
            .changes
            .write_file(computer, id.config_path(), FileData::from_text(""))
            .await?;

        match id {
            ServiceId::Ssh => self.configure_ssh(computer, id).await?,
            ServiceId::Ftp => {
                self.files
                    .changes
                    .ensure_folder(computer, "/Public/Downloads")
                    .await?;
            }
            ServiceId::Http => self.configure_http(computer, id).await?,
            ServiceId::Smtp => {
                self.files
                    .changes
                    .write_file(computer, id.config_path(), FileData::from_text(domain))
                    .await?;
            }
            ServiceId::Criminals | ServiceId::Employees | ServiceId::Students => {
                let viewer = id.record_viewer().expect("a SQL service has a viewer");
                let target = self.resolve_service_address(computer, id).await?;

                self.write_launcher(computer, &format!("/root/{viewer}"), &target)
                    .await?;
            }
            ServiceId::Rshell
            | ServiceId::BankAccount
            | ServiceId::Cam
            | ServiceId::SmartAppliance
            | ServiceId::Adb => {}
            ServiceId::Repository => self.configure_repository(computer, id).await?,
        }

        Ok(())
    }
}

pub struct InstallService {
    pub(crate) computers: greyhack_world_modules::Dep<greyhack_world_core::ComputerService>,
    pub(crate) files: greyhack_world_modules::Dep<greyhack_world_core::FileSystemService>,
    pub(crate) networks: greyhack_world_modules::Dep<greyhack_world_core::NetworkService>,
    pub(crate) mail: greyhack_world_modules::Dep<greyhack_world_npcs::Mail>,
    pub(crate) libraries: greyhack_world_modules::Dep<dyn LibraryVersionService>,
}

impl InstallService {
    pub(crate) fn new(
        computers: greyhack_world_modules::Dep<greyhack_world_core::ComputerService>,
        files: greyhack_world_modules::Dep<greyhack_world_core::FileSystemService>,
        networks: greyhack_world_modules::Dep<greyhack_world_core::NetworkService>,
        mail: greyhack_world_modules::Dep<greyhack_world_npcs::Mail>,
        libraries: greyhack_world_modules::Dep<dyn LibraryVersionService>,
    ) -> Self {
        Self {
            computers,
            files,
            networks,
            mail,
            libraries,
        }
    }
}
