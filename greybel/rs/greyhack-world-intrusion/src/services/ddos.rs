use greyhack_behaviour::{DEFAULT_NET_SPEED, calculate_flood_reboot_threshold};
use greyhack_world_core::{ComputerId, Result};

use crate::{Flood, FloodService};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FloodWarning {
    SuperAdmin,
    CrownShield,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FloodAttempt {
    pub address: String,
    pub warning: Option<FloodWarning>,
    pub flood: Flood,
}

impl FloodService {
    pub async fn flood_from(
        &self,
        computer: ComputerId,
        origin: ComputerId,
    ) -> Result<FloodAttempt> {
        let address = self.networks.topology.read_public_ip(computer).await?;
        let origin = self.networks.topology.read_public_ip(origin).await?;
        let network = self
            .networks
            .topology
            .find_computer(computer)
            .await?
            .map(|row| row.network);
        let main_router = match network {
            Some(network) => self.networks.topology.find_main_router(network).await?,
            None => None,
        };
        let (has_super_admin, net_speed) = match &main_router {
            Some(router) => (
                self.jobs.has_super_admin(router.network).await?,
                self.networks
                    .settings
                    .read_net_speed(router.id)
                    .await?
                    .unwrap_or(DEFAULT_NET_SPEED),
            ),
            None => (false, DEFAULT_NET_SPEED),
        };
        let has_shield = match &main_router {
            Some(router) => self.guilds.has_crown_shield(&router.public_ip).await?,
            None => false,
        };
        let warning = if has_shield {
            Some(FloodWarning::CrownShield)
        } else if has_super_admin {
            Some(FloodWarning::SuperAdmin)
        } else {
            None
        };

        if has_shield {
            return Ok(FloodAttempt {
                address,
                warning,
                flood: Flood::Shield,
            });
        }

        let threshold = calculate_flood_reboot_threshold(net_speed, has_super_admin);
        let flood = self.flood(computer, &origin, threshold).await?;

        if flood == Flood::Reboot
            && let Some(router) = &main_router
            && self
                .guilds
                .is_listed_on_stock_market(router.network)
                .await?
        {
            self.guilds
                .apply_ddos_leaderboard_penalty(&router.public_ip)
                .await?;
        }

        Ok(FloodAttempt {
            address,
            warning,
            flood,
        })
    }
}
