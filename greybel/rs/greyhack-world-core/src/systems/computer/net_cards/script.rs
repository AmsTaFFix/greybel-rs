use greyhack_behaviour::{DeviceKind, GUEST_USER, NetworkKind, is_same_subnet, is_valid_ip};

use crate::systems::NetCardService;
use crate::systems::computer::failure::ComputerFailure;
use crate::{ComputerId, NetCard, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetworkDevice {
    /// `ethN` or `wlanN`.
    pub name: String,
    pub model: String,
    pub monitor_active: bool,
}

/// Grey Hack `ComputerIntrinsics.active_net_card`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveCard {
    None,
    Wifi,
    Ethernet,
}

/// Grey Hack `ComputerIntrinsics.wifi_networks`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WifiScan {
    NoDevice,
    NotWifi,
    Inactive,
    /// BSSID, power in percent, and ESSID of each network in reach.
    Networks(Vec<(String, i32, String)>),
}

/// Fields are `None` when the script gave no text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WifiRequest<'a> {
    pub device: Option<&'a str>,
    pub bssid: Option<&'a str>,
    pub essid: Option<&'a str>,
    pub password: Option<&'a str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SwitchResult {
    /// The computer no longer exists, or the script gave no text for an argument.
    Null,
    Success,
    Refusal(ComputerFailure),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetworkSwitch {
    pub result: SwitchResult,
    /// The next switch must wait.
    pub cooldown: bool,
}

impl NetworkSwitch {
    fn refuse(failure: ComputerFailure, cooldown: bool) -> Self {
        Self {
            result: SwitchResult::Refusal(failure),
            cooldown,
        }
    }
}

impl NetCardService {
    /// Grey Hack `ComputerIntrinsics.network_devices`.
    pub async fn list_network_devices(
        &self,
        computer: ComputerId,
    ) -> Result<Option<Vec<NetworkDevice>>> {
        if self.topology.find_computer(computer).await?.is_none() {
            return Ok(None);
        }

        let cards = self.list_net_cards(computer).await?;
        let names = NetCard::list_interface_names(&cards);

        Ok(Some(
            cards
                .into_iter()
                .zip(names)
                .map(|(card, name)| NetworkDevice {
                    name,
                    model: card.part.name.split(' ').next().unwrap_or("").to_owned(),
                    monitor_active: card.monitor_active,
                })
                .collect(),
        ))
    }

    /// Grey Hack `ComputerIntrinsics.active_net_card`.
    pub async fn find_active_card_kind(&self, computer: ComputerId) -> Result<Option<ActiveCard>> {
        if self.topology.find_computer(computer).await?.is_none() {
            return Ok(None);
        }

        Ok(Some(match self.find_active_net_card(computer).await? {
            None => ActiveCard::None,
            Some(card) if card.wifi => ActiveCard::Wifi,
            Some(_) => ActiveCard::Ethernet,
        }))
    }

    /// Grey Hack `ComputerIntrinsics.wifi_networks`.
    pub async fn scan_wifi(&self, computer: ComputerId, device: &str) -> Result<Option<WifiScan>> {
        if self.topology.find_computer(computer).await?.is_none() {
            return Ok(None);
        }

        let cards = self.list_net_cards(computer).await?;
        let Some(index) = NetCard::find_interface_position(&cards, device) else {
            return Ok(Some(WifiScan::NoDevice));
        };

        if !cards[index].wifi {
            return Ok(Some(WifiScan::NotWifi));
        }

        if self.find_active_net_card(computer).await?.is_none() {
            return Ok(Some(WifiScan::Inactive));
        }

        Ok(Some(WifiScan::Networks(
            self.scan_wifi_networks(computer).await?,
        )))
    }

    /// Grey Hack `ComputerIntrinsics.connect_wifi`.
    pub async fn join_wifi(
        &self,
        computer: ComputerId,
        user: &str,
        request: &WifiRequest<'_>,
        wait: bool,
    ) -> Result<NetworkSwitch> {
        let null = NetworkSwitch {
            result: SwitchResult::Null,
            cooldown: false,
        };

        if user == GUEST_USER {
            return Ok(NetworkSwitch::refuse(ComputerFailure::GuestUser, false));
        }

        let Some(row) = self.topology.find_computer(computer).await? else {
            return Ok(null);
        };

        if row.kind == DeviceKind::Smartphone {
            return Ok(NetworkSwitch::refuse(
                ComputerFailure::SmartphoneWifi,
                false,
            ));
        }

        let WifiRequest {
            device: Some(device),
            bssid: Some(bssid),
            essid: Some(essid),
            password: Some(password),
        } = *request
        else {
            return Ok(null);
        };
        let cards = self.list_net_cards(computer).await?;
        let Some(index) = NetCard::find_interface_position(&cards, device) else {
            return Ok(NetworkSwitch::refuse(
                ComputerFailure::MissingNetDevice,
                false,
            ));
        };

        if !cards[index].wifi {
            return Ok(NetworkSwitch::refuse(ComputerFailure::WifiCardsOnly, false));
        }

        if wait {
            return Ok(NetworkSwitch::refuse(
                ComputerFailure::ReconnectTooSoon,
                false,
            ));
        }

        // Prefer the current network (`NetworkLan.FindRouterLan`).
        let router = match self
            .routers
            .find_lan_router_by_wifi(row.network, bssid, essid)
            .await?
        {
            Some(router) => router,
            None => {
                let Some(router) = self.routers.find_router_by_wifi(bssid, essid).await? else {
                    return Ok(NetworkSwitch::refuse(
                        ComputerFailure::UnknownWifi {
                            bssid: bssid.to_owned(),
                            essid: essid.to_owned(),
                        },
                        true,
                    ));
                };

                // Rented servers join only their own network (`ConfigOS.isRented`).
                if row.network_kind == NetworkKind::RentServer
                    && self.topology.read_public_ip(computer).await? != router.public_ip
                {
                    return Ok(NetworkSwitch::refuse(ComputerFailure::RentedComputer, true));
                }

                if self.settings.is_inactive(router.id.computer()).await? {
                    return Ok(NetworkSwitch::refuse(
                        ComputerFailure::DisabledNetwork,
                        true,
                    ));
                }

                if !self.is_wifi_in_range(computer, router.id).await? {
                    return Ok(NetworkSwitch::refuse(ComputerFailure::OutOfReach, true));
                }

                router
            }
        };

        if router.wifi_password != password {
            return Ok(NetworkSwitch::refuse(
                ComputerFailure::IncorrectWifiPassword,
                true,
            ));
        }

        Ok(NetworkSwitch {
            result: match self.connect_wifi(computer, router.id).await? {
                Ok(()) => SwitchResult::Success,
                Err(failure) => SwitchResult::Refusal(ComputerFailure::NetCard(failure)),
            },
            cooldown: true,
        })
    }

    /// Grey Hack `ComputerIntrinsics.connect_ethernet`.
    pub async fn join_ethernet(
        &self,
        computer: ComputerId,
        user: &str,
        (device, address, gateway): (&str, &str, &str),
        wait: bool,
    ) -> Result<NetworkSwitch> {
        let Some(row) = self.topology.find_computer(computer).await? else {
            return Ok(NetworkSwitch {
                result: SwitchResult::Null,
                cooldown: false,
            });
        };

        if user == GUEST_USER {
            return Ok(NetworkSwitch::refuse(ComputerFailure::GuestUser, false));
        }

        if !is_valid_ip(address) {
            return Ok(NetworkSwitch::refuse(
                ComputerFailure::InvalidAddress,
                false,
            ));
        }

        if !is_valid_ip(gateway) {
            return Ok(NetworkSwitch::refuse(
                ComputerFailure::InvalidGateway,
                false,
            ));
        }

        if !is_same_subnet(address, gateway) {
            return Ok(NetworkSwitch::refuse(
                ComputerFailure::DifferentSubnets,
                false,
            ));
        }

        let cards = self.list_net_cards(computer).await?;
        let Some(index) = NetCard::find_interface_position(&cards, device) else {
            return Ok(NetworkSwitch::refuse(
                ComputerFailure::MissingNetDevice,
                false,
            ));
        };

        if cards[index].wifi {
            return Ok(NetworkSwitch::refuse(
                ComputerFailure::EthernetCardsOnly,
                false,
            ));
        }

        if wait {
            return Ok(NetworkSwitch::refuse(
                ComputerFailure::ReconnectTooSoon,
                false,
            ));
        }

        if computer == self.world.player() {
            if row.rental_home_ip.is_empty() {
                return Ok(NetworkSwitch::refuse(
                    ComputerFailure::NetCard(crate::NetCardFailure::NoRentalHome),
                    true,
                ));
            }

            if self.topology.read_public_ip(computer).await? != row.rental_home_ip
                && self
                    .routers
                    .find_router_at(&row.rental_home_ip)
                    .await?
                    .is_none()
            {
                return Ok(NetworkSwitch::refuse(
                    ComputerFailure::NetCard(crate::NetCardFailure::MissingIsp),
                    true,
                ));
            }
        }

        Ok(NetworkSwitch {
            result: match self.connect_ethernet(computer, address, gateway).await? {
                Ok(()) => SwitchResult::Success,
                Err(failure) => SwitchResult::Refusal(ComputerFailure::NetCard(failure)),
            },
            cooldown: true,
        })
    }
}
