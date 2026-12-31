use greyhack_behaviour::{
    Command, DeviceKind, FIRST_VERSION, FileData, FileKind, FirewallRule, LibraryKind,
    NetworkAdmin, NetworkKind, PermissionSet, Requirement, Reward, SAFE_MODE_TERMINAL,
    SAFE_MODE_TERMINAL_RAM_MB, ServiceId, Side, SmartApplianceSettings, SubscriptionKind,
    WorkPerformance,
};
use greyhack_test_support_client::protocol::test_support::{
    ComputerSnapshot, FileSnapshot, FirewallRuleSnapshot, LanNodeKind, NetworkSnapshot,
    PortSnapshot, RouterSnapshot, TablePortSnapshot,
};
use greyhack_world::World;
use greyhack_world_core::{
    Contact, Hardware, MinerHardware, NetCard, Part, Port, Process, SavedNetwork, User,
};
use greyhack_world_creation::{DeviceLayout, ForwardLayout, LanNodeLayout, NetworkLayout};
use greyhack_world_economy::{
    BankLayout, BankSubscription, CoinLayout, EconomyLayout, OfferLayout, PriceRecord,
    SubWalletLayout, WalletLayout,
};
use greyhack_world_libraries::{
    ComputerDraft, FileSystemDraft, Library, MemoryZone, NodeDraft, RouterDraft, Weakness,
};
use serde::Deserialize;

pub fn to_network_layout(snapshot: &NetworkSnapshot) -> NetworkLayout {
    NetworkLayout {
        kind: NetworkKind::from_game_name(&snapshot.kind).unwrap_or(NetworkKind::Unknown),
        public_ip: snapshot.public_ip.clone(),
        position: if snapshot.position.len() == 2 {
            [snapshot.position[0], snapshot.position[1]]
        } else {
            greyhack_behaviour::calculate_position_for_ip(&snapshot.public_ip)
        },
        // The snapshot has the web address; the domain is what follows its `www.` (`ServerMap.RouterNode.GetDomain`).
        domain: snapshot
            .domain
            .strip_prefix("www.")
            .unwrap_or(&snapshot.domain)
            .to_owned(),
        contact: snapshot
            .rental_contact
            .as_ref()
            .or(snapshot.contact.as_ref())
            .map(|contact| Contact {
                name: contact.name.clone(),
                mail: contact.mail.clone(),
                phone: contact.phone.clone(),
            }),
        inactive: snapshot.is_disabled,
        net_speed: snapshot.net_speed,
        has_rental_admin: snapshot.rental_admin,
        admin: snapshot
            .admin
            .as_ref()
            .filter(|admin| admin.persona_exists)
            .map(|admin| NetworkAdmin {
                intelligence: admin.intelligence,
                pc_experience: admin.pc_experience,
                work_performance: WorkPerformance::from_code(admin.work_performance)
                    .expect("the game's work performance"),
                dead_or_fired: admin.is_dead_or_fired,
            }),
        nodes: snapshot
            .nodes
            .iter()
            .map(|node| LanNodeLayout {
                parent: node.parent.map(|parent| parent as usize),
                gateway: node.gateway.clone(),
                device: match &node.node {
                    LanNodeKind::Router(router) => to_router_layout(&node.local_ip, router),
                    LanNodeKind::Hub => DeviceLayout::Hub,
                    LanNodeKind::Computer(computer) => {
                        DeviceLayout::Computer(Box::new(ComputerDraft {
                            is_hidden: node.is_hidden,
                            ..to_computer_draft(&node.local_ip, computer)
                        }))
                    }
                },
            })
            .collect(),
        library_choices: snapshot
            .library_choices
            .iter()
            .filter_map(|choice| {
                Some((
                    greyhack_behaviour::LibraryKind::from_file_name(&choice.kind)?,
                    choice.version.clone(),
                ))
            })
            .collect(),
    }
}

pub fn to_economy_layout(snapshot: &NetworkSnapshot) -> EconomyLayout {
    EconomyLayout {
        banks: snapshot
            .banks
            .iter()
            .map(|bank| BankLayout {
                number: bank.number.clone(),
                password: bank.password.clone(),
                money: bank.money,
            })
            .collect(),
        // The game stores payments of earlier tests' bank accounts; the copy has only the accounts of the snapshot.
        subscriptions: snapshot
            .subscriptions
            .iter()
            .filter(|payment| {
                snapshot
                    .banks
                    .iter()
                    .any(|bank| bank.number == payment.bank)
            })
            .map(|payment| BankSubscription {
                bank: payment.bank.clone(),
                kind: match payment.kind.as_ref() {
                    "BANK" => SubscriptionKind::Bank,
                    "RENTED" => SubscriptionKind::Rented,
                    "ADMIN" => SubscriptionKind::Admin,
                    other => panic!("the game's payment kind {other}"),
                },
                amount: payment.amount,
                next_payment_at: greyhack_behaviour::parse_date(&payment.next_date),
                public_ips: payment.public_ips.iter().map(ToString::to_string).collect(),
            })
            .collect(),
        coins: snapshot
            .coins
            .iter()
            .map(|coin| CoinLayout {
                name: coin.name.clone(),
                creator_user: coin.creator_user.clone(),
                creator_password: coin.creator_password.clone(),
                address: coin.address.clone(),
                cycle_hours: coin.mine_cycle,
                reward: coin.reward,
                mined_coins: coin.coin_yield,
                max_supply: coin.max_supply,
                price: coin.price,
                prices: coin
                    .prices
                    .iter()
                    .map(|price| PriceRecord {
                        price: price.price,
                        date: price.date.clone(),
                    })
                    .collect(),
            })
            .collect(),
        wallets: snapshot
            .wallets
            .iter()
            .map(|wallet| WalletLayout {
                user: wallet.user.clone(),
                password: wallet.password.clone(),
                pin: wallet.pin.clone(),
                bank: wallet.bank.clone(),
                subwallets: wallet
                    .subwallets
                    .iter()
                    .map(|subwallet| SubWalletLayout {
                        coin: subwallet.coin.clone(),
                        user: subwallet.user.clone(),
                        password: subwallet.password.clone(),
                        balance: subwallet.balance,
                        info: subwallet.info.clone(),
                        wallet_user: wallet.user.clone(),
                    })
                    .collect(),
            })
            .collect(),
        offers: snapshot
            .offers
            .iter()
            .map(|offer| OfferLayout {
                coin: offer.coin.clone(),
                wallet_user: offer.wallet_user.clone(),
                side: if offer.side == "Buy" {
                    Side::Buy
                } else {
                    Side::Sell
                },
                price: offer.price,
                amount: offer.amount,
                subwallet: offer.subwallet.clone(),
            })
            .collect(),
    }
}

fn to_router_layout(local_ip: &str, router: &RouterSnapshot) -> DeviceLayout {
    let (own_ports, forwards): (Vec<&TablePortSnapshot>, Vec<&TablePortSnapshot>) = router
        .ports
        .iter()
        .partition(|port| port.local_ip == local_ip);

    DeviceLayout::Router {
        draft: RouterDraft {
            essid: router.essid.as_ref().map(ToString::to_string),
            bssid: router.bssid.as_ref().map(ToString::to_string),
            wifi_password: router.wifi_password.clone(),
            firewall_rules: router.firewall_rules.iter().map(to_firewall_rule).collect(),
            firewall_active: true,
            computer: Box::new(ComputerDraft {
                kind: if router.kind == "SWITCH" {
                    DeviceKind::Switch
                } else {
                    DeviceKind::Router
                },
                users: router
                    .users
                    .iter()
                    .map(|user| User {
                        groups: user.groups.iter().map(ToString::to_string).collect(),
                        deletable: user.deletable,
                        ..User::new(&user.name, &user.password)
                    })
                    .collect(),
                filesystem: to_filesystem(&router.files),
                ..ComputerDraft::new("router", local_ip)
            }),
        },
        ports: own_ports
            .into_iter()
            .filter_map(|port| {
                Some(Port {
                    number: port.number,
                    service: ServiceId::from_name(&port.service)?,
                    version: normalize_port_version(&port.version),
                    closed: port.is_closed,
                    visible: port.visible,
                })
            })
            .collect(),
        forwards: forwards
            .into_iter()
            .map(|port| ForwardLayout {
                number: port.number,
                lan_ip: port.local_ip.clone(),
                port: port.port,
            })
            .collect(),
    }
}

fn to_firewall_rule(rule: &FirewallRuleSnapshot) -> FirewallRule {
    let parse_field = |value: &str| (value != "Any").then(|| value.to_owned());

    FirewallRule {
        allow: rule.action == "ALLOW",
        port: rule.port.parse().ok(),
        source: parse_field(&rule.source),
        destination: parse_field(&rule.destination),
    }
}

fn to_computer_draft(local_ip: &str, computer: &ComputerSnapshot) -> ComputerDraft {
    ComputerDraft {
        kind: to_device_kind(&computer.kind),
        is_player: computer.player,
        network_kind: NetworkKind::from_game_name(&computer.network_kind),
        users: computer
            .users
            .iter()
            .map(|user| User {
                groups: user.groups.iter().map(ToString::to_string).collect(),
                deletable: user.deletable,
                ..User::new(&user.name, &user.password)
            })
            .collect(),
        processes: computer
            .processes
            .iter()
            .enumerate()
            .map(|(index, process)| Process {
                pid: u32::try_from(index).expect("process indexes fit u32"),
                user: process.user.clone(),
                name: process.name.clone(),
                cpu: 0.0,
                ram_mb: if process.name == SAFE_MODE_TERMINAL {
                    SAFE_MODE_TERMINAL_RAM_MB
                } else {
                    process.ram_mb
                },
                system: process.name == "Xorg"
                    || process.name == "kernel_task"
                    || process.name == SAFE_MODE_TERMINAL,
                service: None,
                is_terminal: process.terminal,
            })
            .collect(),
        rental_home_ip: computer.rental_home_ip.clone(),
        saved_networks: computer
            .network_saves
            .iter()
            .map(|network| SavedNetwork {
                bssid: network.bssid.clone(),
                essid: network.essid.clone(),
                password: network.password.clone(),
                public_ip: network.public_ip.clone(),
            })
            .collect(),
        active_users: computer
            .active_users
            .iter()
            .map(ToString::to_string)
            .collect(),
        ports: computer.ports.iter().filter_map(to_port).collect(),
        filesystem: to_filesystem(&computer.files),
        hardware: to_hardware(computer),
        reboot_end: if computer.is_rebooting { u64::MAX } else { 0 },
        smart: computer.smart.as_ref().map(|smart| SmartApplianceSettings {
            model: smart.model.clone(),
            required_power: smart.power_requirement,
            required_temperature: smart.temperature_requirement,
            power: smart.power,
            temperature: smart.temperature,
            alarm: smart.alarm,
            override_enabled: smart.is_override_enabled,
            recovery_at: smart
                .repair_date
                .as_deref()
                .map_or(0, greyhack_behaviour::parse_date),
        }),
        ..ComputerDraft::new(&computer.name, local_ip)
    }
}

fn to_hardware(computer: &ComputerSnapshot) -> Hardware {
    let active_wifi = match &*computer.active_net_card {
        "WIFI" => Some(true),
        "ETHERNET" => Some(false),
        _ => None,
    };
    let active_index = computer
        .net_cards
        .iter()
        .position(|card| Some(card.wifi) == active_wifi);
    let cards = computer
        .net_cards
        .iter()
        .enumerate()
        .map(|(index, card)| NetCard {
            part: Part::new(&card.name),
            monitor_active: card.is_monitor_enabled,
            active: Some(index) == active_index,
            ..NetCard::new(card.wifi, card.monitor_support)
        })
        .collect();

    let mut hardware = Hardware::new_standard(
        computer.ram_mb,
        computer.disk_mb,
        &MinerHardware {
            gpu_hashrate: computer.gpu_hashrate,
            ..MinerHardware::default()
        },
        cards,
    );

    if let Some(gpu) = hardware.gpus.first_mut() {
        gpu.part.health = computer.gpu_health;
    }

    hardware
}

fn to_device_kind(name: &str) -> DeviceKind {
    match name {
        "CAMERA" => DeviceKind::Camera,
        "SMARTPHONE" => DeviceKind::Smartphone,
        "FRIDGE" => DeviceKind::Fridge,
        "MICROWAVE" => DeviceKind::Microwave,
        _ => DeviceKind::Computer,
    }
}

fn to_port(port: &PortSnapshot) -> Option<Port> {
    Some(Port {
        number: port.number,
        service: ServiceId::from_name(&port.service)?,
        version: normalize_port_version(&port.version),
        closed: port.is_closed,
        visible: port.visible,
    })
}

/// The game reports `unknown` without a valid service library; no script reads the substituted version.
fn normalize_port_version(version: &str) -> String {
    if version == "unknown" {
        FIRST_VERSION.to_owned()
    } else {
        version.to_owned()
    }
}

fn to_filesystem(files: &[FileSnapshot]) -> FileSystemDraft {
    let mut filesystem = FileSystemDraft::new();

    for file in files {
        let (folder, name) = file.path.rsplit_once('/').unwrap_or(("", &file.path));
        let folder = if folder.is_empty() { "/" } else { folder };
        let (Some(parent), Some(permissions)) = (
            filesystem.find_folder(folder, false),
            PermissionSet::parse(&file.permissions),
        ) else {
            continue;
        };
        let mut node = if file.folder {
            NodeDraft::new_folder(name, &file.owner, permissions)
        } else {
            NodeDraft::new_file(name, &file.owner, permissions, to_file_data(file))
        };

        node.group.clone_from(&file.group);
        node.symlink.clone_from(&file.symlink);
        node.is_protected = file.is_protected;
        node.timestamp = file.timestamp;
        node.library = (FileKind::from_layout(file.type_file, file.binary) == FileKind::Library)
            .then(|| parse_library(&file.content))
            .flatten()
            .map(Box::new);
        filesystem.add(parent, node);
    }

    // The snapshot's dates are the game's, after its template shift.
    filesystem.with_absolute_dates()
}

fn to_file_data(file: &FileSnapshot) -> FileData {
    let kind = FileKind::from_layout(file.type_file, file.binary);

    FileData {
        kind,
        content: file.content.clone(),
        command: (kind == FileKind::Binary)
            .then(|| Command::from_name(&file.command))
            .flatten(),
        command_name: file.command.clone(),
        size: file.size,
        encrypt_password: file.encrypt_password.clone(),
        ..FileData::default()
    }
}

pub fn register_latest_libraries(world: &World, snapshot: &NetworkSnapshot) {
    greybel_test_support::future::block_on(world.begin())
        .expect("the mirrored library transaction begins");
    for content in &snapshot.latest_libraries {
        if let Some(library) = parse_library(content) {
            greybel_test_support::future::block_on(
                world.modules.libraries.updates.register_library(&library),
            )
            .expect("the game's newest library is registered");
        }
    }

    for history in &snapshot.library_history {
        for content in &history.contents {
            if let Some(library) = parse_library(content) {
                greybel_test_support::future::block_on(
                    world
                        .modules
                        .libraries
                        .updates
                        .register_saved_library(&library),
                )
                .expect("the game's saved library history is registered");
            }
        }
    }

    let Some(router) = greybel_test_support::future::block_on(
        world
            .modules
            .core
            .networks
            .find_router_at(&snapshot.public_ip),
    )
    .expect("the mirrored network lookup") else {
        return;
    };
    let choices: Vec<_> = snapshot
        .library_choices
        .iter()
        .filter_map(|choice| {
            Some((
                greyhack_behaviour::LibraryKind::from_file_name(&choice.kind)?,
                choice.version.clone(),
            ))
        })
        .collect();

    greybel_test_support::future::block_on(async {
        if choices.is_empty() {
            world
                .modules
                .libraries
                .updates
                .ensure_network_library_choices(router.network, &snapshot.public_ip)
                .await
        } else {
            world
                .modules
                .libraries
                .updates
                .set_network_library_choices(router.network, &choices)
                .await
        }
    })
    .expect("the mirrored router-node library choices");
    greybel_test_support::future::block_on(
        world
            .modules
            .libraries
            .updates
            .apply_network_choices_to_computers(router.network),
    )
    .expect("the mirrored computers use the router-node choices");
    greybel_test_support::future::block_on(world.commit())
        .expect("the mirrored library transaction commits");
}

pub fn parse_library(content: &str) -> Option<Library> {
    let game = serde_json::from_str::<GameLibrary>(content).ok()?;

    Some(Library {
        kind: LibraryKind::ALL
            .iter()
            .copied()
            .find(|kind| kind.code() == game.id_lib)?,
        version: game.version.to_string(),
        zones: game
            .zones
            .into_iter()
            .map(|zone| {
                Some(MemoryZone {
                    address: zone.address,
                    hide: zone.hide,
                    weaknesses: zone
                        .weaknesses
                        .into_iter()
                        .map(|weakness| {
                            let requirements = weakness
                                .requirements
                                .iter()
                                .filter_map(|code| {
                                    Requirement::ALL
                                        .iter()
                                        .copied()
                                        .find(|requirement| requirement.code() == *code)
                                })
                                .collect::<Vec<_>>();
                            let required_lib = requirements
                                .contains(&Requirement::Library)
                                .then(|| {
                                    LibraryKind::ALL
                                        .iter()
                                        .copied()
                                        .find(|kind| kind.code() == weakness.required_lib)
                                })
                                .flatten();

                            Some(Weakness {
                                remote: weakness.remote,
                                unsec_value: weakness.unsec_value,
                                details: weakness.details,
                                requirements,
                                reward: Reward::ALL
                                    .iter()
                                    .copied()
                                    .find(|reward| reward.code() == weakness.result.reward)?,
                                user: weakness.result.user,
                                required_lib,
                                req_lib_version: weakness.req_lib_version.unwrap_or_default(),
                                metaxploit_version: weakness.metaxploit_version.to_string(),
                                num_register_users: weakness.result.num_register_users,
                                num_port_forward: weakness.result.num_port_forward,
                                num_conn_gateway: weakness.result.num_conn_gateway,
                                path_exist: weakness.result.path_exist,
                                random_path: weakness.result.random_path,
                            })
                        })
                        .collect::<Option<Vec<_>>>()?,
                })
            })
            .collect::<Option<Vec<_>>>()?,
    })
}

#[derive(Deserialize)]
struct GameLibrary {
    #[serde(rename = "idLib")]
    id_lib: i64,
    version: GameVersion,
    #[serde(rename = "listaZonaMem", deserialize_with = "deserialize_game_zones")]
    zones: Vec<GameZone>,
}

#[derive(Deserialize)]
struct GameVersion {
    version: [u32; 3],
}

impl std::fmt::Display for GameVersion {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "{}.{}.{}",
            self.version[0], self.version[1], self.version[2]
        )
    }
}

#[derive(Deserialize)]
struct GameZone {
    address: String,
    hide: bool,
    #[serde(rename = "vulnerabs")]
    weaknesses: Vec<GameWeakness>,
}

#[derive(Deserialize)]
struct GameWeakness {
    #[serde(rename = "isRemote")]
    remote: bool,
    #[serde(rename = "unsecValue")]
    unsec_value: String,
    details: String,
    #[serde(rename = "requiredActions")]
    requirements: Vec<i64>,
    #[serde(rename = "helperHackResult")]
    result: GameResult,
    #[serde(rename = "requiredLib")]
    required_lib: i64,
    #[serde(rename = "reqLibVersion")]
    req_lib_version: Option<String>,
    #[serde(rename = "metaxploitVersion")]
    metaxploit_version: GameVersion,
}

#[derive(Deserialize)]
struct GameResult {
    #[serde(rename = "hackResult")]
    reward: i64,
    user: String,
    #[serde(rename = "numRegisterUsers")]
    num_register_users: u32,
    #[serde(rename = "numPortForward")]
    num_port_forward: u32,
    #[serde(rename = "numConnGateway")]
    num_conn_gateway: u32,
    #[serde(rename = "pathExist")]
    path_exist: String,
    #[serde(rename = "randomPath")]
    random_path: String,
}

/// Deserializes the dictionary without sorting its addresses: the game scans them in insertion order.
fn deserialize_game_zones<'de, D>(deserializer: D) -> Result<Vec<GameZone>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct ZoneVisitor;

    impl<'de> serde::de::Visitor<'de> for ZoneVisitor {
        type Value = Vec<GameZone>;

        fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            formatter.write_str("the game's memory-zone dictionary")
        }

        fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
        where
            A: serde::de::MapAccess<'de>,
        {
            let mut zones = Vec::new();

            while let Some((_, zone)) = map.next_entry::<String, GameZone>()? {
                zones.push(zone);
            }

            Ok(zones)
        }
    }

    deserializer.deserialize_map(ZoneVisitor)
}
