use greyhack_behaviour::{LanFailure, LibraryKind, Requirement, Reward, is_lan_ip, is_same_subnet};
use greyhack_world_core::{ComputerId, Result, RouterId};

use super::report::{
    AttackResult, ExploitLog, ExploitOutcome, ExploitReport, UnmetRequirement,
    create_attack_report, create_report,
};
use crate::{OverflowService, Weakness};

impl OverflowService {
    pub async fn overflow_router(
        &self,
        router: RouterId,
        address: &str,
        unsec_value: &str,
        session_computer: ComputerId,
        reach: (&str, ComputerId),
        args: &str,
    ) -> Result<ExploitReport> {
        if self
            .networks
            .settings
            .is_inactive(router.computer())
            .await?
        {
            return Ok(create_report(
                ExploitLog::Nothing,
                ExploitOutcome::DisabledNetwork,
            ));
        }

        let kernel = self.networks.routers.find_kernel_file(router).await?;
        let library = match &kernel {
            Some(kernel) => self.generator.full_library_of(kernel).await?,
            None => None,
        };
        let weakness = library.and_then(|library| library.weakness(address, unsec_value).cloned());
        let Some(weakness) = weakness else {
            return Ok(create_report(
                ExploitLog::MissingWeakness,
                ExploitOutcome::NoEffect,
            ));
        };

        if self
            .guilds
            .is_crown_shield_network(router.computer())
            .await?
        {
            return Ok(create_report(
                ExploitLog::CrownShield,
                ExploitOutcome::NoEffect,
            ));
        }

        if weakness.reward != Reward::FirewallDisable
            && let Some(failure) = self.check_router_reach(router, reach).await?
        {
            return Ok(create_report(
                ExploitLog::ConnectionRefusal(failure),
                ExploitOutcome::NoEffect,
            ));
        }

        if let Some(unmet) = self
            .find_unmet_router_requirement(router, &weakness, session_computer)
            .await?
        {
            return Ok(create_attack_report(
                None,
                AttackResult::Unmet(unmet),
                ExploitOutcome::NoEffect,
            ));
        }

        let report = self
            .perform_overflow(router.computer(), &weakness, args, None)
            .await?;

        self.versions
            .count_attack_use(
                &LibraryKind::KernelRouter.file_name(),
                (address, unsec_value, weakness.reward),
                &report.outcome,
            )
            .await?;

        Ok(report)
    }
}

impl OverflowService {
    pub async fn check_router_reach(
        &self,
        router: RouterId,
        (address, origin): (&str, ComputerId),
    ) -> Result<Option<LanFailure>> {
        let Some(origin_row) = self.computers.find_computer(origin).await? else {
            return Ok(None);
        };
        let Some(router_row) = self.networks.find_router(router).await? else {
            return Ok(None);
        };
        let source = if is_lan_ip(address) {
            origin_row.local_ip
        } else {
            self.networks.topology.read_public_ip(origin).await?
        };

        if source == address {
            return Ok(None);
        }

        self.networks
            .reach
            .check_firewall_ping_status(router_row.network, &source, address, 0)
            .await
    }

    pub async fn find_unmet_router_requirement(
        &self,
        router: RouterId,
        weakness: &Weakness,
        session_computer: ComputerId,
    ) -> Result<Option<UnmetRequirement>> {
        let devices = self.networks.topology.list_devices(router).await?.len();
        let too_few_users = weakness
            .requirements
            .contains(&Requirement::NumberUsersRegister)
            && u32::try_from(devices).expect("value fits the target integer type")
                < weakness.num_register_users;

        if too_few_users {
            return Ok(Some(UnmetRequirement::TooFewUsers));
        }

        let Some(router) = self.networks.routers.find_router(router).await? else {
            return Ok(Some(UnmetRequirement::TargetMissing));
        };
        let local_ip = router.local_ip.clone();

        if weakness.requirements.contains(&Requirement::LocalNetwork)
            && !self
                .networks
                .topology
                .find_computer(session_computer)
                .await?
                .is_some_and(|computer| is_same_subnet(&computer.local_ip, &local_ip))
        {
            return Ok(Some(UnmetRequirement::OtherSubnet));
        }

        if weakness.requirements.contains(&Requirement::PortForward) {
            let forward_count = self
                .networks
                .router_config
                .list_port_forwards(router.id)
                .await?
                .into_iter()
                .filter(|forward| forward.lan_ip == local_ip)
                .count();

            if forward_count < weakness.num_port_forward as usize {
                return Ok(Some(UnmetRequirement::TooFewPortForwards));
            }
        }

        if weakness.requirements.contains(&Requirement::ConnGateway)
            && self
                .networks
                .routers
                .count_router_gateway_connections(router.id)
                .await?
                < weakness.num_conn_gateway as usize
        {
            return Ok(Some(UnmetRequirement::TooFewGatewayConnections));
        }

        Ok(None)
    }
}
