use greyhack_behaviour::{WIFI_RANGE, calculate_map_distance, calculate_signal_strength};

use crate::systems::NetCardService;
use crate::{
    Computer, ComputerId, LanPlace, NetCard, NetCardFailure, Result, Router, RouterId,
    SavedNetwork, SavedWifiFailure,
};

impl NetCardService {
    pub async fn scan_wifi_networks(
        &self,
        computer: ComputerId,
    ) -> Result<Vec<(String, i32, String)>> {
        let Some(source) = self.topology.find_router_of(computer).await? else {
            return Ok(Vec::new());
        };
        let source = source.map;
        let mut networks: Vec<_> = self
            .routers
            .list_routers_in_range(source)
            .await?
            .into_iter()
            .map(|router| {
                let distance = calculate_map_distance(source, router.map);
                let strength = calculate_signal_strength(distance);

                (
                    distance,
                    (
                        router.bssid.clone().unwrap_or_default(),
                        strength,
                        router.essid.clone().unwrap_or_default(),
                    ),
                )
            })
            .collect();

        networks.sort_by(|a, b| a.0.total_cmp(&b.0));

        Ok(networks.into_iter().map(|(_, network)| network).collect())
    }

    /// Within the 0.5-unit Wi-Fi range.
    pub async fn is_wifi_in_range(&self, computer: ComputerId, router: RouterId) -> Result<bool> {
        let Some(source) = self.topology.find_router_of(computer).await? else {
            return Ok(false);
        };
        let Some(target) = self.routers.find_router(router).await? else {
            return Ok(false);
        };

        Ok(calculate_map_distance(source.map, target.map) < WIFI_RANGE)
    }

    /// Grey Hack `NetworkLan.ConnectWifi`.
    pub async fn connect_wifi(
        &self,
        computer: ComputerId,
        router: RouterId,
    ) -> Result<Result<(), NetCardFailure>> {
        let Some(target) = self.router_rows.find_router(router).await? else {
            return Ok(Err(NetCardFailure::UnknownRouter));
        };
        let Some(device) = self.computer_rows.find_computer(computer).await? else {
            return Ok(Err(NetCardFailure::ComputerUnavailable));
        };
        let Some(lan) = self.lan.build_lan(target.network).await? else {
            return Ok(Err(NetCardFailure::UnknownRouter));
        };
        let on_this_wifi = device.router == Some(router)
            && self
                .find_active_net_card(computer)
                .await?
                .is_some_and(|card| card.wifi);
        let local_ip = if on_this_wifi {
            device.local_ip.clone()
        } else {
            lan.find_next_address(&target.local_ip)
        };
        let place = LanPlace::new_computer(router.computer(), router, &target.local_ip);
        let connection = self.move_to(device, &place, local_ip, true).await?;

        if connection.is_ok() {
            // Grey Hack saves the network most recent last (`ConfigOS.AddSavedNetwork`).
            let network = SavedNetwork::from_router(&target);
            let password_hash = self.users.register_password(&network.password).await?;

            self.computer_rows
                .add_saved_network(computer, &network, &password_hash)
                .await?;
        }

        Ok(connection)
    }

    /// Grey Hack `ConfigOS.savedNetworks`, most recent last.
    pub async fn list_saved_networks(&self, computer: ComputerId) -> Result<Vec<SavedNetwork>> {
        self.computer_rows.list_saved_networks(computer).await
    }

    /// Grey Hack `PlayerComputer.AutoConnectWifi`.
    pub async fn auto_connect_wifi(&self) -> Result<Result<(), SavedWifiFailure>> {
        let player = self.world.player();
        let Some(latest) = self.computer_rows.list_saved_networks(player).await?.pop() else {
            // The game enables Wi-Fi without checking the card (`IwconfigUIServerRpc`).
            let _ = self.activate_card(player, true).await?;

            return Ok(Ok(()));
        };
        let cards = self.hardware_rows.list_net_cards(player).await?;

        if NetCard::find_interface_position(&cards, "wlan0").is_none() {
            return Ok(Err(SavedWifiFailure::NoWlan0));
        }

        let Some(router) = self.find_saved_router(&latest).await? else {
            return Ok(Err(SavedWifiFailure::UnknownRouter));
        };

        if self.settings.is_inactive(router.id.computer()).await? {
            return Ok(Err(SavedWifiFailure::NonPayment));
        }

        if !self.is_wifi_in_range(player, router.id).await? {
            return Ok(Err(SavedWifiFailure::OutOfRange));
        }

        if router.wifi_password != latest.password {
            return Ok(Err(SavedWifiFailure::IncorrectPassword));
        }

        Ok(self
            .connect_wifi(player, router.id)
            .await?
            .map_err(SavedWifiFailure::Connection))
    }

    /// Grey Hack `ServerMap.GetRouter(bssid, essid, publicIp)`.
    async fn find_saved_router(&self, network: &SavedNetwork) -> Result<Option<Router>> {
        if let Some(router) = self
            .routers
            .find_router_by_wifi(&network.bssid, &network.essid)
            .await?
        {
            return Ok(Some(router));
        }

        if network.public_ip.is_empty() {
            return Ok(None);
        }

        let Some(main) = self.routers.find_router_at(&network.public_ip).await? else {
            return Ok(None);
        };

        self.routers
            .find_lan_router_by_wifi(main.network, &network.bssid, &network.essid)
            .await
    }

    /// Grey Hack `NetworkLan.ConnectEthernet`.
    pub async fn connect_ethernet(
        &self,
        computer: ComputerId,
        address: &str,
        gateway: &str,
    ) -> Result<Result<(), NetCardFailure>> {
        let Some(device) = self.computer_rows.find_computer(computer).await? else {
            return Ok(Err(NetCardFailure::ComputerUnavailable));
        };

        if self.settings.is_inactive(computer).await? {
            return Ok(Err(NetCardFailure::DisabledHomeNetwork));
        }

        if device.local_ip == gateway {
            return Ok(Err(NetCardFailure::SelfGateway));
        }

        let Some(lan) = self.lan.build_lan(device.network).await? else {
            return Ok(Err(NetCardFailure::UnknownGateway(gateway.to_owned())));
        };
        let Some(gateway_node) = lan.find(gateway) else {
            return Ok(Err(NetCardFailure::UnknownGateway(gateway.to_owned())));
        };

        if let Some(other) = lan.find(address) {
            let wifi = self
                .find_active_net_card(computer)
                .await?
                .is_some_and(|card| card.wifi);

            if lan.node(other).key == computer && wifi {
                return self.activate_card(computer, false).await;
            }

            return Ok(Err(NetCardFailure::AddressInUse(address.to_owned())));
        }

        let parent = if lan.node(gateway_node).is_device() {
            gateway_node
        } else {
            lan.parent(gateway_node).unwrap_or(gateway_node)
        };
        let Some(main) = self.topology.find_main_router(device.network).await? else {
            return Ok(Err(NetCardFailure::UnknownGateway(gateway.to_owned())));
        };
        let place = LanPlace::new_computer(lan.node(parent).key, main.id, gateway);

        self.move_to(device, &place, address.to_owned(), false)
            .await
    }

    async fn move_to(
        &self,
        mut device: Computer,
        place: &LanPlace,
        local_ip: String,
        wifi: bool,
    ) -> Result<Result<(), NetCardFailure>> {
        let computer = device.id;

        if let Err(failure) = self.activate_card(computer, wifi).await? {
            return Ok(Err(failure));
        }

        if let Some(old) = device.router.filter(|old| Some(*old) != place.router) {
            self.router_rows
                .remove_port_forwards_to(old, computer)
                .await?;
        }

        self.computer_rows.move_computer(computer, place).await?;

        device = self
            .computer_rows
            .find_computer(computer)
            .await?
            .unwrap_or(device);
        device.local_ip = local_ip;
        self.computer_rows.save_computer(&device).await?;

        Ok(Ok(()))
    }

    async fn activate_card(
        &self,
        computer: ComputerId,
        wifi: bool,
    ) -> Result<Result<(), NetCardFailure>> {
        let cards = self.hardware_rows.list_net_cards(computer).await?;
        let Some(card) = cards.iter().position(|card| card.wifi == wifi) else {
            return Ok(Err(if wifi {
                NetCardFailure::NoWifiCard
            } else {
                NetCardFailure::NoEthernetCard
            }));
        };

        for (index, other) in cards.iter().enumerate() {
            let active = index == card;

            if other.active != active {
                self.hardware_rows
                    .save_net_card(
                        computer,
                        index,
                        &NetCard {
                            active,
                            ..other.clone()
                        },
                    )
                    .await?;
            }
        }

        Ok(Ok(()))
    }

    /// Installation order determines interface names.
    pub async fn list_net_cards(&self, computer: ComputerId) -> Result<Vec<NetCard>> {
        self.hardware_rows.list_net_cards(computer).await
    }

    pub async fn find_active_net_card(&self, computer: ComputerId) -> Result<Option<NetCard>> {
        Ok(self
            .hardware_rows
            .list_net_cards(computer)
            .await?
            .into_iter()
            .find(|card| card.active))
    }

    /// Grey Hack `HardwareHelperServer.InstallHardware`.
    pub async fn add_net_card(&self, computer: ComputerId, card: &NetCard) -> Result<bool> {
        if !self.computer_rows.has_computer(computer).await? {
            return Ok(false);
        }

        self.hardware_rows.insert_net_card(computer, card).await?;

        Ok(true)
    }

    pub async fn save_net_card(
        &self,
        computer: ComputerId,
        index: usize,
        card: &NetCard,
    ) -> Result<()> {
        self.hardware_rows
            .save_net_card(computer, index, card)
            .await
    }
}
