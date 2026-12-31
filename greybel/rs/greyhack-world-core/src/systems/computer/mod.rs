use std::rc::Rc;

use greyhack_behaviour::ServiceId;
use greyhack_world_modules::Dep;

use crate::storage::{ComputerRepository, HardwareRepository, PersonRepository, UserRepository};
use crate::systems::computer::hardware::HardwareService;
use crate::systems::{LogService, ProcessService, Startup, UserService};
use crate::{
    Computer, ComputerDraft, ComputerId, LanPlace, LibraryId, NetworkId, Person, PersonId, Port,
    Process, Result, RouterId, User,
};

pub mod failure;
pub mod filesystem;
pub mod hardware;
pub mod library_version_service;
pub mod logs;
pub mod net_cards;
pub mod player_trace_service;
pub mod processes;
pub mod startup;
pub mod users;

pub struct ComputerService {
    pub(crate) computer_rows: Rc<ComputerRepository>,
    pub(crate) hardware_rows: Rc<HardwareRepository>,
    pub(crate) user_rows: Rc<UserRepository>,
    pub(crate) person_rows: Rc<PersonRepository>,
    pub hardware: Dep<HardwareService>,
    pub users: Dep<UserService>,
    pub processes: Dep<ProcessService>,
    pub startup: Dep<Startup>,
    pub logs: Dep<LogService>,
}

impl ComputerService {
    pub(crate) fn new(
        registry: &Rc<greyhack_world_modules::Registry>,
        computer_rows: Rc<ComputerRepository>,
        hardware_rows: Rc<HardwareRepository>,
        user_rows: Rc<UserRepository>,
        person_rows: Rc<PersonRepository>,
    ) -> Self {
        Self {
            computer_rows,
            hardware_rows,
            user_rows,
            person_rows,
            hardware: registry.request(),
            users: registry.request(),
            processes: registry.request(),
            startup: registry.request(),
            logs: registry.request(),
        }
    }
}

impl ComputerService {
    pub async fn clear_computer_contents(&self, computer: ComputerId) -> Result<()> {
        self.computer_rows.clear_computer_contents(computer).await
    }

    pub async fn remove_computer(&self, id: ComputerId) -> Result<()> {
        self.computer_rows.remove_computer(id).await
    }

    pub async fn find_computer(&self, id: ComputerId) -> Result<Option<Computer>> {
        self.computer_rows.find_computer(id).await
    }

    pub async fn has_computer(&self, id: ComputerId) -> Result<bool> {
        self.computer_rows.has_computer(id).await
    }

    pub async fn list_computers_in(&self, network: NetworkId) -> Result<Vec<Computer>> {
        self.computer_rows.list_computers_in(network).await
    }

    pub async fn list_computer_ids_of(&self, router: RouterId) -> Result<Vec<ComputerId>> {
        self.computer_rows.list_computer_ids_of(router).await
    }

    pub async fn list_computer_ids_in(&self, network: NetworkId) -> Result<Vec<ComputerId>> {
        self.computer_rows.list_computer_ids_in(network).await
    }

    pub async fn save_computer(&self, computer: &Computer) -> Result<()> {
        self.computer_rows.save_computer(computer).await
    }

    pub async fn insert_computer_row<L, S>(
        &self,
        draft: &ComputerDraft<L, S>,
        network: NetworkId,
        place: Option<&LanPlace>,
    ) -> Result<ComputerId> {
        self.computer_rows
            .insert_computer_row(draft, network, place)
            .await
    }

    pub async fn insert_computer_at_with<L, S>(
        &self,
        draft: &ComputerDraft<L, S>,
        network: NetworkId,
        place: Option<&LanPlace>,
        library_id: impl AsyncFn(&L) -> Result<crate::LibraryId>,
    ) -> Result<ComputerId> {
        self.hardware
            .insert_computer_at_with(draft, network, place, library_id)
            .await
    }

    pub async fn list_processes(&self, computer: ComputerId) -> Result<Vec<Process>> {
        self.computer_rows.list_processes(computer).await
    }

    pub async fn insert_process(&self, computer: ComputerId, process: &Process) -> Result<()> {
        self.computer_rows.insert_process(computer, process).await
    }

    pub async fn list_ports(&self, computer: ComputerId) -> Result<Vec<Port>> {
        self.computer_rows.list_ports(computer).await
    }

    pub async fn find_port(&self, computer: ComputerId, number: u16) -> Result<Option<Port>> {
        self.computer_rows.find_port(computer, number).await
    }

    pub async fn find_service_port(
        &self,
        computer: ComputerId,
        service: ServiceId,
    ) -> Result<Option<Port>> {
        self.computer_rows
            .find_service_port(computer, service)
            .await
    }

    pub async fn insert_port(
        &self,
        computer: ComputerId,
        port: &Port,
        library: LibraryId,
    ) -> Result<()> {
        self.computer_rows
            .insert_port(computer, port, library)
            .await
    }

    pub async fn remove_service_ports(
        &self,
        computer: ComputerId,
        service: ServiceId,
    ) -> Result<()> {
        self.computer_rows
            .remove_service_ports(computer, service)
            .await
    }

    pub async fn list_sessions(&self, computer: ComputerId) -> Result<Vec<String>> {
        self.computer_rows.list_sessions(computer).await
    }

    pub async fn insert_session(&self, computer: ComputerId, user: &str) -> Result<()> {
        self.computer_rows.insert_session(computer, user).await
    }

    pub async fn remove_session(&self, computer: ComputerId, user: &str) -> Result<bool> {
        self.computer_rows.remove_session(computer, user).await
    }

    pub async fn read_hardware(&self, computer: ComputerId) -> Result<crate::model::Hardware> {
        self.hardware_rows.read_hardware(computer).await
    }

    pub async fn insert_hardware(
        &self,
        computer: ComputerId,
        hardware: &crate::model::Hardware,
    ) -> Result<()> {
        self.hardware_rows.insert_hardware(computer, hardware).await
    }

    pub async fn register_password(&self, plain: &str) -> Result<String> {
        self.user_rows.register_password(plain).await
    }

    pub async fn list_users(&self, computer: ComputerId) -> Result<Vec<User>> {
        self.user_rows.list_users(computer).await
    }

    pub async fn find_user(&self, computer: ComputerId, name: &str) -> Result<Option<User>> {
        self.user_rows.find_user(computer, name).await
    }

    pub async fn find_person_on(&self, computer: ComputerId) -> Result<Option<PersonId>> {
        self.user_rows.find_person_on(computer).await
    }

    pub async fn insert_user(&self, computer: ComputerId, user: &User) -> Result<()> {
        self.user_rows.insert_user(computer, user).await
    }

    pub async fn save_user(&self, computer: ComputerId, user: &User) -> Result<()> {
        self.user_rows.save_user(computer, user).await
    }

    pub async fn remove_user(&self, computer: ComputerId, name: &str) -> Result<bool> {
        self.user_rows.remove_user(computer, name).await
    }

    pub async fn find_person(&self, id: PersonId) -> Result<Option<Person>> {
        self.person_rows.find_person(id).await
    }

    pub async fn insert_person(&self, person: &Person) -> Result<PersonId> {
        self.person_rows.insert_person(person).await
    }

    pub async fn save_person(&self, person: &Person) -> Result<()> {
        self.person_rows.save_person(person).await
    }
}
