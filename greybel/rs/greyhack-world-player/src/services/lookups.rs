use greyhack_behaviour::{
    DeviceKind, FileKind, LibraryClass, Permission, Refusal, check_ctf_password, is_lan_ip,
    is_valid_ip, verify_password,
};
use greyhack_world_core::{ComputerId, Login, Result, RouterId, WorldError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerAccount {
    MailAddress,
    BankNumber,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FolderLookup {
    Missing,
    Denial,
    Folder(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderChange {
    pub has_current_folder: bool,
    pub target: FolderLookup,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IncludedLibrary {
    pub class: LibraryClass,
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CtfPasswordFailure {
    NoAccount,
    Refusal(Refusal),
}

impl Player {
    pub async fn resolve_network_router(
        &self,
        computer: ComputerId,
        terminal_computers: &[ComputerId],
        address: &str,
    ) -> Result<Option<RouterId>> {
        if !self
            .networks
            .reach
            .is_network_active(computer, terminal_computers)
            .await?
        {
            return Ok(None);
        }

        if address.is_empty() {
            Ok(self
                .networks
                .topology
                .find_computer(computer)
                .await?
                .and_then(|computer| computer.router))
        } else if !is_valid_ip(address) {
            Ok(None)
        } else if is_lan_ip(address) {
            self.resolve_lan_device(computer, address, &[DeviceKind::Router, DeviceKind::Switch])
                .await
        } else {
            self.network_generation.router_or_generate(address).await
        }
    }

    pub async fn resolve_lan_switch(
        &self,
        computer: ComputerId,
        address: &str,
    ) -> Result<Option<RouterId>> {
        if !is_valid_ip(address) || !is_lan_ip(address) {
            return Ok(None);
        }

        self.resolve_lan_device(computer, address, &[DeviceKind::Switch])
            .await
    }

    pub async fn change_folder(
        &self,
        computer: ComputerId,
        user: &str,
        current: &str,
        path: &str,
    ) -> Result<Option<FolderChange>> {
        if self
            .networks
            .topology
            .find_computer(computer)
            .await?
            .is_none()
        {
            return Ok(None);
        }

        let user = self.computers.users.find_user(computer, user).await?;
        let target = match self.files.lookup.find_folder(computer, path, true).await? {
            None => FolderLookup::Missing,
            Some(folder)
                if !self
                    .files
                    .permissions
                    .can_access(&folder, user.as_ref())
                    .await?
                    || !self
                        .files
                        .permissions
                        .has_node_permission(&folder, Permission::Execute, user.as_ref())
                        .await? =>
            {
                FolderLookup::Denial
            }
            Some(folder) => FolderLookup::Folder(folder.path),
        };
        let has_current_folder = self
            .files
            .lookup
            .find_folder(computer, current, true)
            .await?
            .is_some();

        Ok(Some(FolderChange {
            has_current_folder,
            target,
        }))
    }

    pub async fn resolve_included_library(
        &self,
        computer: ComputerId,
        path: &str,
    ) -> Result<Option<IncludedLibrary>> {
        if self
            .networks
            .topology
            .find_computer(computer)
            .await?
            .is_none()
        {
            return Ok(None);
        }

        let Some(node) = self.files.lookup.find_file(computer, path, true).await? else {
            return Ok(None);
        };

        let Some(data) = node.data().filter(|data| data.kind == FileKind::Library) else {
            return Ok(None);
        };

        let Some(library) = self.generator.full_library_of(&node).await? else {
            if data.content.is_empty() {
                return Ok(None);
            }

            serde_json::from_str::<serde_json::Value>(&data.content)
                .map_err(|error| WorldError::MalformedLibrary(error.to_string()))?;

            return Ok(None);
        };

        Ok(
            LibraryClass::from_kind(library.kind).map(|class| IncludedLibrary {
                class,
                version: library.version,
            }),
        )
    }

    pub async fn player_account(
        &self,
        computer: ComputerId,
        account: PlayerAccount,
    ) -> Result<Option<String>> {
        if !self.world.is_player(computer) {
            return Ok(None);
        }

        let Some(person) = self.npcs.person(self.world.player_person()).await? else {
            return Ok(None);
        };
        let value = match account {
            PlayerAccount::MailAddress => self.mail.mail_address(person.id).await?,
            PlayerAccount::BankNumber => self.bank.bank_number(person.id).await?,
        };

        Ok(value.filter(|account| !account.is_empty()))
    }

    pub async fn mail_login_from(
        &self,
        computer: ComputerId,
        terminal_computers: &[ComputerId],
        address: &str,
        password: &str,
    ) -> Result<Option<Login>> {
        if !self
            .networks
            .reach
            .is_network_active(computer, terminal_computers)
            .await?
        {
            return Ok(None);
        }

        Ok(Some(
            self.mail
                .authenticate_mail_account(address, password)
                .await?,
        ))
    }

    pub async fn verify_ctf_login(&self, event: &str, user: &str, password: &str) -> Result<bool> {
        Ok(self.ctf.ctf_event(event).await?.is_some_and(|event| {
            event.user == user && verify_password(&event.password_hash, password)
        }))
    }

    pub async fn change_ctf_password(
        &self,
        computer: ComputerId,
        password: &str,
    ) -> Result<std::result::Result<(), CtfPasswordFailure>> {
        if self.ctf.ctf_account(computer).await?.is_none() {
            return Ok(Err(CtfPasswordFailure::NoAccount));
        }

        if let Err(refusal) = check_ctf_password(password) {
            return Ok(Err(CtfPasswordFailure::Refusal(refusal)));
        }

        self.ctf.reset_ctf_password(computer, password).await?;

        Ok(Ok(()))
    }
}

impl Player {
    pub async fn resolve_lan_device(
        &self,
        computer: ComputerId,
        address: &str,
        kinds: &[DeviceKind],
    ) -> Result<Option<RouterId>> {
        let Some(network) = self
            .networks
            .topology
            .find_computer(computer)
            .await?
            .map(|computer| computer.network)
        else {
            return Ok(None);
        };
        let Some(lan) = self.networks.lan.build_lan(network).await? else {
            return Ok(None);
        };

        Ok(lan
            .find(address)
            .map(|node| lan.node(node))
            .filter(|node| kinds.contains(&node.kind))
            .map(|node| RouterId::from_computer(node.key)))
    }
}

pub struct Player {
    pub(crate) world: greyhack_world_core::WorldRef,
    pub(crate) computers: greyhack_world_modules::Dep<greyhack_world_core::ComputerService>,
    pub(crate) files: greyhack_world_modules::Dep<greyhack_world_core::FileSystemService>,
    pub(crate) networks: greyhack_world_modules::Dep<greyhack_world_core::NetworkService>,
    pub(crate) network_generation:
        greyhack_world_modules::Dep<greyhack_world_creation::NetworkGenerationService>,
    pub(crate) generator: greyhack_world_modules::Dep<greyhack_world_libraries::LibraryFileService>,
    pub(crate) mail: greyhack_world_modules::Dep<greyhack_world_npcs::Mail>,
    pub(crate) npcs: greyhack_world_modules::Dep<greyhack_world_npcs::NpcService>,
    pub(crate) bank: greyhack_world_modules::Dep<greyhack_world_economy::Bank>,
    pub(crate) ctf: greyhack_world_modules::Dep<crate::Ctf>,
}

impl Player {
    pub(crate) fn new(registry: &std::rc::Rc<greyhack_world_modules::Registry>) -> Self {
        Self {
            world: registry.world::<greyhack_world_core::WorldRef>().clone(),
            computers: registry.request(),
            files: registry.request(),
            networks: registry.request(),
            network_generation: registry.request(),
            generator: registry.request(),
            mail: registry.request(),
            npcs: registry.request(),
            bank: registry.request(),
            ctf: registry.request(),
        }
    }
}
