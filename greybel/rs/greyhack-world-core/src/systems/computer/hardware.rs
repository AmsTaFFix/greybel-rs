use std::rc::Rc;

use greyhack_world_modules::Dep;

use crate::storage::{
    ComputerRepository, HardwareRepository, LibraryIdentityRepository, NodeRepository,
    UserRepository,
};
use crate::systems::UserService;
use crate::{ComputerDraft, ComputerId, LanPlace, NetworkId, Port, Result, WorldRef};

impl HardwareService {
    pub async fn insert_computer_at_with<L, S>(
        &self,
        draft: &ComputerDraft<L, S>,
        network: NetworkId,
        place: Option<&LanPlace>,
        library_id: impl AsyncFn(&L) -> Result<crate::LibraryId>,
    ) -> Result<ComputerId> {
        let id = self
            .computer_rows
            .insert_computer_row(draft, network, place)
            .await?;

        self.device_rows
            .insert_hardware(id, &draft.hardware)
            .await?;

        for user in &draft.users {
            self.user_rows.insert_user(id, user).await?;
        }

        for process in &draft.processes {
            self.computer_rows.insert_process(id, process).await?;
        }

        self.node_rows
            .insert_filesystem_with(id, &draft.filesystem, library_id)
            .await?;

        for port in &draft.ports {
            let library = self
                .library_rows
                .resolve_library_row(port.service.library_kind(), &port.version)
                .await?;

            self.computer_rows.insert_port(id, port, library).await?;
        }

        for network in &draft.saved_networks {
            let password_hash = self.users.register_password(&network.password).await?;

            self.computer_rows
                .add_saved_network(id, network, &password_hash)
                .await?;
        }

        for user in &draft.active_users {
            self.computer_rows.insert_session(id, user).await?;
        }

        Ok(id)
    }

    pub async fn read_hardware(&self, computer: ComputerId) -> Result<crate::model::Hardware> {
        self.device_rows.read_hardware(computer).await
    }

    pub async fn find_port(&self, computer: ComputerId, number: u16) -> Result<Option<Port>> {
        self.computer_rows.find_port(computer, number).await
    }

    /// Preserves kind and weaknesses (`RedGlobal.ShouldRestore`).
    pub async fn set_library_version(
        &self,
        computer: ComputerId,
        path: &str,
        version: &str,
    ) -> Result<bool> {
        let services = self.libraries.clone();

        services
            .set_library_version(&self.world, computer, path, version)
            .await
    }

    /// Each service has a versioned client library (`RedGlobal.ShouldRestore`).
    pub async fn set_port_library_version(
        &self,
        computer: ComputerId,
        number: u16,
        version: &str,
    ) -> Result<bool> {
        let Some(port) = self.find_port(computer, number).await? else {
            return Ok(false);
        };
        let library = self
            .library_rows
            .resolve_library_row(port.service.library_kind(), version)
            .await?;

        self.computer_rows
            .set_port_library(computer, number, library)
            .await
    }
}

pub struct HardwareService {
    pub(crate) world: WorldRef,
    pub(crate) computer_rows: Rc<ComputerRepository>,
    pub(crate) device_rows: Rc<HardwareRepository>,
    pub(crate) node_rows: Rc<NodeRepository>,
    pub(crate) user_rows: Rc<UserRepository>,
    pub(crate) library_rows: Rc<LibraryIdentityRepository>,
    pub(crate) users: Dep<UserService>,
    pub libraries: Dep<dyn crate::LibraryVersionService>,
}

impl HardwareService {
    pub(crate) fn new(
        registry: &Rc<greyhack_world_modules::Registry>,
        computer_rows: Rc<ComputerRepository>,
        device_rows: Rc<HardwareRepository>,
        node_rows: Rc<NodeRepository>,
        user_rows: Rc<UserRepository>,
        library_rows: Rc<LibraryIdentityRepository>,
    ) -> Self {
        Self {
            world: registry.world::<WorldRef>().clone(),
            libraries: registry.request(),
            computer_rows,
            device_rows,
            node_rows,
            user_rows,
            library_rows,
            users: registry.request(),
        }
    }
}
