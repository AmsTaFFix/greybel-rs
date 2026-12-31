use greyhack_behaviour::{
    CLOCK_PROGRAM_NAME, CLOCK_PROGRAM_PATH, DeviceKind, FileData, NetworkKind, Rng,
};
use greyhack_world_core::{ComputerId, LanPlace, Result, RouterId};

use crate::NetworkGenerationService;
use crate::generation::{ComputerOptions, computer};

impl NetworkGenerationService {
    pub async fn add_computer_to(
        &self,
        router: RouterId,
        options: &ComputerOptions,
    ) -> Result<Option<ComputerId>> {
        self.add_device_to(router, options, DeviceKind::Computer)
            .await
    }

    pub async fn add_device_to(
        &self,
        router: RouterId,
        options: &ComputerOptions,
        device_kind: DeviceKind,
    ) -> Result<Option<ComputerId>> {
        // One world draw per device makes later generation independent of the content source.
        self.world.world_mut().rng.skip(1);

        let Some(network) = self.networks.find_router(router).await? else {
            return Ok(None);
        };
        let used_addresses: Vec<String> = self
            .computers
            .list_computers_in(network.network)
            .await?
            .into_iter()
            .map(|computer| computer.local_ip)
            .collect();
        let mut lan_rng = Rng::from_parts(self.world.seed(), &[&network.public_ip, "lan"]);
        let Some(lan_ip) = computer::resolve_lan_address(
            &mut lan_rng,
            &network.local_ip,
            &used_addresses,
            options.lan_ip.as_ref(),
        ) else {
            return Ok(None);
        };
        let kind = self
            .networks
            .settings
            .find_network(network.network)
            .await?
            .map(|network| network.kind);
        let (mut draft, mut port_forwards) = self.generate_computer(
            (&network.public_ip, &lan_ip),
            options,
            device_kind,
            kind.unwrap_or(NetworkKind::Unknown),
            device_kind == DeviceKind::Computer,
        );

        self.updates
            .start_with_reported_libraries(network.network, &mut draft)
            .await?;

        for forward in &mut port_forwards {
            if let Some(port) = draft
                .ports
                .iter()
                .find(|port| port.number == forward.number)
            {
                forward.version.clone_from(&port.version);
            }
        }

        let computer = self
            .libraries
            .insert_full_computer(
                &draft,
                network.network,
                &LanPlace::new_computer(router.computer(), network.main, &network.local_ip),
            )
            .await?;

        if let Some(smart) = &draft.smart {
            self.appliances
                .save_smart_settings(computer, Some(smart))
                .await?;
        }

        for port in &port_forwards {
            self.networks
                .insert_port_forward(network.main, port.number, computer, port.number)
                .await?;
            self.installs
                .install_service(computer, port.service, &port.version)
                .await?;
        }

        if device_kind == DeviceKind::Smartphone {
            self.add_clock_program(computer).await?;
        }

        if let Some(kind) = kind {
            self.installs.configure_shop(computer, kind).await?;
        }

        Ok(Some(computer))
    }

    pub async fn add_clock_program(&self, phone: ComputerId) -> Result<()> {
        self.files
            .changes
            .write_file(
                phone,
                CLOCK_PROGRAM_PATH,
                FileData::from_binary_size(FileData::calculate_binary_size(
                    CLOCK_PROGRAM_NAME,
                    false,
                )),
            )
            .await?;

        Ok(())
    }
}
