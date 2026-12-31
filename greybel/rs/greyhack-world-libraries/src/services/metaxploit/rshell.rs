use greyhack_behaviour::{NetworkKind, Refusal, ServiceId, check_process_name};
use greyhack_world_core::systems::network::connect::ServiceCheck;
use greyhack_world_core::{ComputerId, Result};

use crate::{Metaxploit, ReverseShell, RshellFailure};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RshellClientFailure {
    Refusal(Refusal),
    Connection(RshellFailure),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RshellServerFailure {
    NoService,
    ForwardMissing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RshellRemoveFailure {
    NoService,
    ForwardMissing,
    CtfNetwork,
    ExpectedList,
    OnlyReverseShells,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RshellClient {
    pub computer: ComputerId,
    pub user: String,
    pub pid: u32,
}

impl Metaxploit {
    pub async fn connect_reverse_shell(
        &self,
        from: ComputerId,
        address: &str,
        port: u16,
        shell: &ReverseShell,
        terminal_computers: &[ComputerId],
    ) -> Result<Result<(), RshellFailure>> {
        let Some(router) = self.networks.routers.find_router_at(address).await? else {
            return Ok(Err(RshellFailure::UnknownAddress));
        };
        let server = match self
            .networks
            .lan
            .build_port_table(router.id)
            .await?
            .into_iter()
            .find(|entry| entry.number == port)
        {
            Some(entry) => {
                self.networks
                    .topology
                    .find_device(router.network, &entry.lan_ip)
                    .await?
            }
            None => None,
        };
        let Some(server) = server else {
            return Ok(Err(RshellFailure::MissingServer));
        };
        let source = self.networks.topology.read_public_ip(from).await?;

        if let Some(failure) = self
            .networks
            .connect
            .check_service(&ServiceCheck {
                target: server,
                service: ServiceId::Rshell,
                source: &source,
                address,
                port,
                firewall: true,
                terminal_computers,
            })
            .await?
        {
            return Ok(Err(RshellFailure::Service(failure)));
        }

        if !self
            .reverse_shells
            .insert_reverse_shell(router.id, shell)
            .await?
        {
            return Ok(Err(RshellFailure::Limit));
        }

        Ok(Ok(()))
    }

    pub async fn start_reverse_shell(
        &self,
        computer: ComputerId,
        user: &str,
        address: &str,
        port: u16,
        process_name: &str,
        terminal_computers: &[ComputerId],
    ) -> Result<Option<Result<(), RshellClientFailure>>> {
        if self
            .networks
            .topology
            .find_computer(computer)
            .await?
            .is_none()
        {
            return Ok(None);
        }

        if let Err(refusal) = check_process_name(process_name) {
            return Ok(Some(Err(RshellClientFailure::Refusal(refusal))));
        }

        let pid = self
            .computers
            .processes
            .spawn_process(computer, user, process_name, None)
            .await?;
        let shell = ReverseShell {
            computer,
            port,
            user: user.to_owned(),
            pid,
            creation_second: self.world.time_seconds(),
        };

        Ok(Some(
            self.connect_reverse_shell(computer, address, port, &shell, terminal_computers)
                .await?
                .map_err(RshellClientFailure::Connection),
        ))
    }

    pub async fn rshell_clients(
        &self,
        computer: ComputerId,
    ) -> Result<Option<std::result::Result<Vec<RshellClient>, RshellServerFailure>>> {
        let Some(computer) = self.networks.topology.find_computer(computer).await? else {
            return Ok(None);
        };

        if !self
            .computers
            .processes
            .has_service(computer.id, ServiceId::Rshell)
            .await?
        {
            return Ok(Some(Err(RshellServerFailure::NoService)));
        }

        let Some(router) = (match computer.router {
            Some(router) => self.networks.routers.find_router(router).await?,
            None => None,
        }) else {
            return Ok(None);
        };
        let forward = self
            .networks
            .router_config
            .list_port_forwards(router.id)
            .await?
            .into_iter()
            .find(|forward| {
                forward.port.service == ServiceId::Rshell && forward.lan_ip == computer.local_ip
            })
            .map(|forward| forward.number);
        let Some(forward) = forward else {
            return Ok(Some(Err(RshellServerFailure::ForwardMissing)));
        };
        let mut clients = Vec::new();

        for shell in self.reverse_shells.reverse_shells(router.id).await? {
            if shell.port != forward {
                continue;
            }

            let remote = self.networks.topology.find_computer(shell.computer).await?;
            let has_process = self
                .computers
                .processes
                .find_process(shell.computer, shell.pid)
                .await?
                .is_some();
            let is_active = remote.is_some_and(|computer| {
                has_process && shell.creation_second >= computer.reboot_end
            });
            let is_network_active = !self.networks.settings.is_inactive(shell.computer).await?;

            if is_active && is_network_active {
                clients.push(RshellClient {
                    computer: shell.computer,
                    user: shell.user,
                    pid: shell.pid,
                });
            } else {
                self.reverse_shells
                    .remove_reverse_shell(router.id, shell.computer, shell.pid)
                    .await?;
            }
        }

        Ok(Some(Ok(clients)))
    }

    pub async fn remove_rshell_clients(
        &self,
        computer: ComputerId,
        selection: std::result::Result<Option<&[RshellClient]>, RshellRemoveFailure>,
    ) -> Result<Option<std::result::Result<bool, RshellRemoveFailure>>> {
        let Some(computer) = self.networks.topology.find_computer(computer).await? else {
            return Ok(None);
        };

        if computer.network_kind == NetworkKind::Ctf {
            return Ok(Some(Err(RshellRemoveFailure::CtfNetwork)));
        }

        if !self
            .computers
            .processes
            .has_service(computer.id, ServiceId::Rshell)
            .await?
        {
            return Ok(Some(Err(RshellRemoveFailure::NoService)));
        }

        let selection = match selection {
            Ok(selection) => selection,
            Err(failure) => return Ok(Some(Err(failure))),
        };
        let Some(router) = (match computer.router {
            Some(router) => self.networks.routers.find_router(router).await?,
            None => None,
        }) else {
            return Ok(None);
        };
        let forward = self
            .networks
            .router_config
            .list_port_forwards(router.id)
            .await?
            .into_iter()
            .find(|forward| {
                forward.port.service == ServiceId::Rshell && forward.lan_ip == computer.local_ip
            })
            .map(|forward| forward.number);
        let Some(forward) = forward else {
            return Ok(Some(Err(RshellRemoveFailure::ForwardMissing)));
        };
        let mut has_removal = false;

        for shell in self.reverse_shells.reverse_shells(router.id).await? {
            let matches_selection = selection.is_none_or(|shells| {
                shells
                    .iter()
                    .any(|client| client.computer == shell.computer && client.pid == shell.pid)
            });

            if shell.port == forward && matches_selection {
                has_removal |= self
                    .reverse_shells
                    .remove_reverse_shell(router.id, shell.computer, shell.pid)
                    .await?;
            }
        }

        Ok(Some(Ok(has_removal)))
    }
}
