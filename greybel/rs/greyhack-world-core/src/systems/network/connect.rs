//! Grey Hack `PlayerUtils.ConnectToService`, `Networking.CheckServiceOnline`.

use std::rc::Rc;

use greyhack_behaviour::{FileKind, ServiceId, is_lan_ip, is_valid_ip, to_library_path};
use greyhack_world_modules::Dep;

use super::reach::ReachFailure;
use crate::storage::{ComputerRepository, RouterRepository};
use crate::systems::{
    FileLookup, NetworkConnect as NetworkConnectService, NetworkReach, NetworkTopology, Startup,
    UserService,
};
use crate::{ComputerId, ConnectionFailure, Login, LoginFailure, Result, ServiceFailure, WorldRef};

/// Published to packet-capture subscribers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoginPacket {
    pub source: ComputerId,
    pub destination: ComputerId,
    pub address: String,
    pub port: u16,
    pub user: String,
    pub password: String,
}

impl greyhack_world_effects::Event for LoginPacket {}

struct ServiceLogin<'a> {
    from: ComputerId,
    terminal_computers: &'a [ComputerId],
    address: &'a str,
    port: u16,
    service: &'a str,
    user: &'a str,
    password: &'a str,
}

/// Grey Hack `Networking.CheckServiceOnline`.
#[derive(Clone, Copy)]
pub struct ServiceCheck<'a> {
    pub target: ComputerId,
    pub service: ServiceId,
    pub source: &'a str,
    pub address: &'a str,
    pub port: u16,
    /// Rejects connections a LAN firewall blocks.
    pub firewall: bool,
    pub terminal_computers: &'a [ComputerId],
}

/// Retains the target regardless of credential acceptance (`PlayerUtils.ConnectToService`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceHandshake {
    pub target: ComputerId,
    pub result: Result<(), LoginFailure>,
}

impl NetworkConnectService {
    /// Grey Hack `Networking.CheckServiceOnline`; `firewall` also rejects LAN-blocked connections.
    pub async fn check_service(&self, check: &ServiceCheck<'_>) -> Result<Option<ServiceFailure>> {
        let ServiceCheck {
            target,
            service,
            source,
            address,
            port,
            firewall,
            terminal_computers,
        } = *check;

        if !is_valid_ip(source) {
            return Ok(Some(ServiceFailure::NoInternet));
        }

        if !self.reach.is_available(target).await?
            || !self
                .reach
                .is_network_active(target, terminal_computers)
                .await?
        {
            return Ok(Some(ServiceFailure::HostDown));
        }

        let Some(open_port) = self
            .computer_rows
            .find_service_port(target, service)
            .await?
            .map(|open| open.number)
        else {
            return Ok(Some(ServiceFailure::MissingService(service)));
        };

        if is_lan_ip(address) {
            if open_port != port {
                return Ok(Some(ServiceFailure::InvalidServicePort));
            }
        } else {
            let forward = match self.topology.find_main_router_of(target).await? {
                Some(router) => self
                    .router_rows
                    .find_port_forward(router.id, port)
                    .await?
                    .map(|forward| forward.port.number),
                None => None,
            };

            match forward {
                None => return Ok(Some(ServiceFailure::MissingPortForward)),
                Some(forward) if forward != open_port => {
                    return Ok(Some(ServiceFailure::InvalidServicePort));
                }
                Some(_) => {}
            }
        }

        let Some(file) = self
            .lookup
            .find_file(target, &to_library_path(service.library()), true)
            .await?
        else {
            return Ok(Some(ServiceFailure::MissingLibrary(service)));
        };

        if file
            .data()
            .is_none_or(|data| data.kind != FileKind::Library)
        {
            return Ok(Some(ServiceFailure::InvalidLibrary(service)));
        }

        let main_router = self.topology.find_main_router_of(target).await?;

        if let Some(router) = &main_router
            && !self.reach.is_available(router.id.computer()).await?
        {
            return Ok(Some(ServiceFailure::MainRouterDown));
        }

        let library = service.library();

        if !self.startup.is_valid_library(&file, &library).await? {
            return Ok(Some(ServiceFailure::UnexpectedLibrary(library)));
        }

        if firewall
            && let Some(router) = main_router
            && let Some(failure) = self
                .reach
                .check_firewall_ping_status(router.network, source, address, port)
                .await?
        {
            return Ok(Some(ServiceFailure::Lan(failure)));
        }

        // Grey Hack `Computer.IsOutGoingConnectionOk`.
        if !self.reach.is_reachable_through(target).await? {
            return Ok(Some(ServiceFailure::RemoteNetworkDown));
        }

        Ok(None)
    }

    /// Records the plaintext login packet (`PlayerUtils.ConnectToService`, `PlayerUtils.ConnectService`).
    #[allow(clippy::too_many_arguments)]
    pub async fn connect_service(
        &self,
        from: ComputerId,
        address: &str,
        port: u16,
        service: &str,
        user: &str,
        password: &str,
        terminal_computers: &[ComputerId],
    ) -> Result<Result<ComputerId, LoginFailure>> {
        let handshake = self
            .connect_service_handshake(
                from,
                address,
                port,
                service,
                user,
                password,
                terminal_computers,
            )
            .await?;

        if let Ok(handshake) = &handshake {
            self.world.events().publish(LoginPacket {
                source: from,
                destination: handshake.target,
                address: address.to_owned(),
                port,
                user: user.to_owned(),
                password: password.to_owned(),
            });
        }

        Ok(handshake.and_then(|handshake| handshake.result.map(|()| handshake.target)))
    }

    /// No packet; retains reached computers on failure (`PlayerUtils.ConnectToService`, `ShellIntrinsics.connect_service`).
    #[allow(clippy::too_many_arguments)]
    pub async fn connect_service_handshake(
        &self,
        from: ComputerId,
        address: &str,
        port: u16,
        service: &str,
        user: &str,
        password: &str,
        terminal_computers: &[ComputerId],
    ) -> Result<Result<ServiceHandshake, LoginFailure>> {
        let login = ServiceLogin {
            from,
            terminal_computers,
            address,
            port,
            service,
            user,
            password,
        };

        self.connect_service_impl(login).await
    }

    async fn connect_service_impl(
        &self,
        login: ServiceLogin<'_>,
    ) -> Result<Result<ServiceHandshake, LoginFailure>> {
        let ServiceLogin {
            from,
            terminal_computers,
            address,
            port,
            service,
            user,
            password,
        } = login;
        let Some(service_id) = ServiceId::from_name(service)
            .filter(|id| matches!(id, ServiceId::Ssh | ServiceId::Ftp))
        else {
            return Ok(Err(LoginFailure::InvalidService));
        };
        let target = match self.reach.reach_with_target(from, address, port).await? {
            Ok(target) => target,
            Err(ReachFailure::BeforeComputer(failure)) => {
                return Ok(Err(LoginFailure::Connection(failure)));
            }
            Err(ReachFailure::AtComputer { target, failure }) => {
                return Ok(Ok(ServiceHandshake {
                    target,
                    result: Err(LoginFailure::Connection(failure)),
                }));
            }
        };
        let source = self.topology.read_public_ip(from).await?;

        if let Some(failure) = self
            .check_service(&ServiceCheck {
                target,
                service: service_id,
                source: &source,
                address,
                port,
                firewall: false,
                terminal_computers,
            })
            .await?
        {
            return Ok(Err(LoginFailure::Service(failure)));
        }

        let result = match self.users.check_login(target, user, password).await? {
            Login::Valid => Ok(()),
            Login::InvalidCredentials => Err(LoginFailure::IncorrectPassword),
            Login::AccountInactive => Err(LoginFailure::AccountInactive),
        };

        Ok(Ok(ServiceHandshake { target, result }))
    }

    /// Grey Hack `PlayerUtils.ConnectComputer`.
    pub async fn connect_computer(
        &self,
        from: ComputerId,
        address: &str,
        port: u16,
    ) -> Result<Result<ComputerId, ConnectionFailure>> {
        self.reach.reach(from, address, port).await
    }
}

pub struct NetworkConnect {
    pub(crate) world: WorldRef,
    pub(crate) reach: Dep<NetworkReach>,
    pub(crate) topology: Dep<NetworkTopology>,
    pub(crate) computer_rows: Rc<ComputerRepository>,
    pub(crate) router_rows: Rc<RouterRepository>,
    pub(crate) lookup: Dep<FileLookup>,
    pub(crate) startup: Dep<Startup>,
    pub(crate) users: Dep<UserService>,
}

impl NetworkConnect {
    pub(crate) fn new(
        registry: &Rc<greyhack_world_modules::Registry>,
        computer_rows: Rc<ComputerRepository>,
        router_rows: Rc<RouterRepository>,
    ) -> Self {
        Self {
            world: registry.world::<WorldRef>().clone(),
            reach: registry.request(),
            topology: registry.request(),
            computer_rows,
            router_rows,
            lookup: registry.request(),
            startup: registry.request(),
            users: registry.request(),
        }
    }
}
