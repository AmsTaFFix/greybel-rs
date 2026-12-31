use greybel_test_support::game::headless::Game;
use greyhack_test_support_client::protocol::test_support::{
    FixtureNetworkReply, FixtureService, FixtureTarget, FixtureTargetReply, LanNodeKind,
    NetworkSnapshot,
};
use greyhack_test_support_client::{TestClient, TestClientOptions};

pub const DEFAULT_NETWORK_KIND: &str = "Supermercados";

pub async fn connect_test_client(game: &Game) -> TestClient {
    TestClient::connect(TestClientOptions {
        request_timeout: std::time::Duration::from_secs(120),
        ..TestClientOptions::with_port(game.test_port())
    })
    .await
    .expect("the test-support protocol connects")
}

/// Freezes the game clock so NPC logins cannot change active users between the snapshot and the script run.
pub async fn setup_player(client: &TestClient) -> String {
    let player_reply = client
        .setup_player()
        .await
        .expect("the player fixture is created");

    // Use a fresh network because reused game sessions retain changes made by earlier tests.
    let network = create_ssh_network(client).await;

    join_network(client, &network.public_ip).await;
    client
        .freeze_clock()
        .await
        .expect("the game clock is stopped");

    player_reply.user.clone()
}

pub async fn create_ssh_network(client: &TestClient) -> FixtureNetworkReply {
    create_ssh_network_with_kind(client, DEFAULT_NETWORK_KIND).await
}

pub async fn create_ssh_network_with_kind(client: &TestClient, kind: &str) -> FixtureNetworkReply {
    create_service_network(client, kind, "ssh", 10_022, 10_022).await
}

pub async fn create_service_network(
    client: &TestClient,
    kind: &str,
    service: &str,
    internal_port: u16,
    public_port: u16,
) -> FixtureNetworkReply {
    client
        .create_fixture_network(
            kind,
            "flat",
            false,
            vec![FixtureTarget {
                name: service.to_owned(),
                device: "COMPUTER".to_owned(),
                location: "main".to_owned(),
                root_password: String::new(),
                library_state: String::new(),
                services: vec![FixtureService {
                    service: service.to_owned(),
                    internal_port,
                    public_port: Some(public_port),
                    oldest_library: false,
                }],
            }],
        )
        .await
        .expect("the service fixture is created")
}

pub async fn create_two_computer_network(client: &TestClient) -> FixtureNetworkReply {
    let targets = [("first", 10_022), ("second", 10_023)]
        .into_iter()
        .map(|(name, port)| FixtureTarget {
            name: name.to_owned(),
            device: "COMPUTER".to_owned(),
            location: "main".to_owned(),
            root_password: String::new(),
            library_state: String::new(),
            services: vec![FixtureService {
                service: "ssh".to_owned(),
                internal_port: port,
                public_port: Some(port),
                oldest_library: false,
            }],
        })
        .collect();

    client
        .create_fixture_network(DEFAULT_NETWORK_KIND, "flat", false, targets)
        .await
        .expect("the network with two computers is created")
}

pub async fn create_old_ssh_network(client: &TestClient) -> FixtureNetworkReply {
    client
        .create_fixture_network(
            DEFAULT_NETWORK_KIND,
            "flat",
            false,
            vec![FixtureTarget {
                name: "ssh".to_owned(),
                device: "COMPUTER".to_owned(),
                location: "main".to_owned(),
                root_password: String::new(),
                library_state: String::new(),
                services: vec![FixtureService {
                    service: "ssh".to_owned(),
                    internal_port: 10_022,
                    public_port: Some(10_022),
                    oldest_library: true,
                }],
            }],
        )
        .await
        .expect("the old SSH fixture is created")
}

pub async fn create_router_update_network(client: &TestClient) -> FixtureNetworkReply {
    client
        .create_fixture_network(DEFAULT_NETWORK_KIND, "flat", true, Vec::new())
        .await
        .expect("the router update fixture is created")
}

pub async fn create_dual_service_network(client: &TestClient) -> FixtureNetworkReply {
    client
        .create_fixture_network(
            DEFAULT_NETWORK_KIND,
            "flat",
            false,
            vec![FixtureTarget {
                name: "dual".to_owned(),
                device: "COMPUTER".to_owned(),
                location: "main".to_owned(),
                root_password: String::new(),
                library_state: String::new(),
                services: vec![
                    FixtureService {
                        service: "ssh".to_owned(),
                        internal_port: 10_022,
                        public_port: Some(10_022),
                        oldest_library: false,
                    },
                    FixtureService {
                        service: "ftp".to_owned(),
                        internal_port: 10_021,
                        public_port: Some(10_021),
                        oldest_library: false,
                    },
                ],
            }],
        )
        .await
        .expect("the dual-service fixture is created")
}

pub async fn create_ssh_smtp_network(client: &TestClient) -> FixtureNetworkReply {
    client
        .create_fixture_network(
            DEFAULT_NETWORK_KIND,
            "flat",
            false,
            vec![FixtureTarget {
                name: "mail".to_owned(),
                device: "COMPUTER".to_owned(),
                location: "main".to_owned(),
                root_password: String::new(),
                library_state: String::new(),
                services: vec![
                    FixtureService {
                        service: "ssh".to_owned(),
                        internal_port: 10_022,
                        public_port: Some(10_022),
                        oldest_library: false,
                    },
                    FixtureService {
                        service: "smtp".to_owned(),
                        internal_port: 10_025,
                        public_port: Some(10_025),
                        oldest_library: false,
                    },
                ],
            }],
        )
        .await
        .expect("the ssh and smtp fixture is created")
}

pub async fn create_smtp_network(client: &TestClient) -> FixtureNetworkReply {
    create_service_network(client, "MailServices", "smtp", 10_025, 10_025).await
}

pub async fn create_public_smtp_network(client: &TestClient) -> FixtureNetworkReply {
    create_service_network(client, DEFAULT_NETWORK_KIND, "smtp", 25, 25).await
}

pub async fn create_ftp_network(client: &TestClient) -> FixtureNetworkReply {
    create_service_network(client, DEFAULT_NETWORK_KIND, "ftp", 10_021, 10_021).await
}

pub async fn create_router_ssh_network(client: &TestClient, switch: bool) -> FixtureNetworkReply {
    create_router_ssh_network_with_kind(client, DEFAULT_NETWORK_KIND, switch).await
}

pub async fn create_router_ssh_network_with_kind(
    client: &TestClient,
    kind: &str,
    switch: bool,
) -> FixtureNetworkReply {
    client
        .create_fixture_network(
            kind,
            if switch { "router_switch" } else { "router" },
            false,
            vec![FixtureTarget {
                name: "ssh".to_owned(),
                device: "COMPUTER".to_owned(),
                location: "main".to_owned(),
                root_password: String::new(),
                library_state: String::new(),
                services: vec![FixtureService {
                    service: "ssh".to_owned(),
                    internal_port: 10_022,
                    public_port: Some(10_022),
                    oldest_library: false,
                }],
            }],
        )
        .await
        .expect("the router fixture is created")
}

pub async fn create_routed_ssh_network(client: &TestClient) -> FixtureNetworkReply {
    client
        .create_fixture_network(
            DEFAULT_NETWORK_KIND,
            "router",
            false,
            vec![FixtureTarget {
                name: "ssh".to_owned(),
                device: "COMPUTER".to_owned(),
                location: "lan_router".to_owned(),
                root_password: String::new(),
                library_state: String::new(),
                services: vec![FixtureService {
                    service: "ssh".to_owned(),
                    internal_port: 10_022,
                    public_port: None,
                    oldest_library: false,
                }],
            }],
        )
        .await
        .expect("the routed SSH fixture is created")
}

pub async fn create_smartphone_network(client: &TestClient) -> FixtureNetworkReply {
    client
        .create_fixture_network(
            DEFAULT_NETWORK_KIND,
            "flat",
            false,
            vec![FixtureTarget {
                name: "phone".to_owned(),
                device: "SMARTPHONE".to_owned(),
                location: "main".to_owned(),
                root_password: String::new(),
                library_state: String::new(),
                services: vec![FixtureService {
                    service: "ssh".to_owned(),
                    internal_port: 10_022,
                    public_port: Some(10_022),
                    oldest_library: false,
                }],
            }],
        )
        .await
        .expect("the smartphone fixture is created")
}

pub async fn create_fridge_network(client: &TestClient) -> FixtureNetworkReply {
    client
        .create_fixture_network(
            "FastFood",
            "flat",
            false,
            vec![FixtureTarget {
                name: "fridge".to_owned(),
                device: "FRIDGE".to_owned(),
                location: "main".to_owned(),
                root_password: String::new(),
                library_state: String::new(),
                services: vec![FixtureService {
                    service: "smartappliance".to_owned(),
                    internal_port: 1221,
                    public_port: None,
                    oldest_library: false,
                }],
            }],
        )
        .await
        .expect("the fridge fixture is created")
}

pub async fn create_adminless_fridge_network(client: &TestClient) -> FixtureNetworkReply {
    client
        .create_fixture_network(
            "RentServer",
            "flat",
            false,
            vec![FixtureTarget {
                name: "fridge".to_owned(),
                device: "FRIDGE".to_owned(),
                location: "main".to_owned(),
                root_password: String::new(),
                library_state: String::new(),
                services: vec![FixtureService {
                    service: "smartappliance".to_owned(),
                    internal_port: 1221,
                    public_port: None,
                    oldest_library: false,
                }],
            }],
        )
        .await
        .expect("the adminless fridge fixture is created")
}

pub async fn create_empty_network(client: &TestClient, kind: &str) -> FixtureNetworkReply {
    client
        .create_fixture_network(kind, "flat", false, Vec::new())
        .await
        .expect("the empty fixture is created")
}

pub async fn create_police_workstation(client: &TestClient) -> FixtureNetworkReply {
    client
        .create_fixture_network(
            "Comisaria",
            "flat",
            false,
            vec![
                FixtureTarget {
                    name: "criminals".to_owned(),
                    device: "COMPUTER".to_owned(),
                    location: "main".to_owned(),
                    root_password: String::new(),
                    library_state: String::new(),
                    services: vec![FixtureService {
                        service: "criminals".to_owned(),
                        internal_port: 154,
                        public_port: None,
                        oldest_library: false,
                    }],
                },
                FixtureTarget {
                    name: "workstation".to_owned(),
                    device: "COMPUTER".to_owned(),
                    location: "main".to_owned(),
                    root_password: String::new(),
                    library_state: String::new(),
                    services: vec![FixtureService {
                        service: "ssh".to_owned(),
                        internal_port: 10_022,
                        public_port: Some(10_022),
                        oldest_library: false,
                    }],
                },
            ],
        )
        .await
        .expect("the police workstation fixture is created")
}

pub async fn create_hackshop_repository(client: &TestClient) -> FixtureNetworkReply {
    client
        .create_fixture_network(
            "HackShop",
            "flat",
            false,
            vec![FixtureTarget {
                name: "repository".to_owned(),
                device: "COMPUTER".to_owned(),
                location: "main".to_owned(),
                root_password: String::new(),
                library_state: String::new(),
                services: vec![
                    FixtureService {
                        service: "http".to_owned(),
                        internal_port: 80,
                        public_port: None,
                        oldest_library: false,
                    },
                    FixtureService {
                        service: "repository".to_owned(),
                        internal_port: 6312,
                        public_port: None,
                        oldest_library: false,
                    },
                ],
            }],
        )
        .await
        .expect("the HackShop repository fixture is created")
}

pub async fn create_mail_network(client: &TestClient, npc_computers: usize) -> FixtureNetworkReply {
    let mut targets = vec![FixtureTarget {
        name: "smtp".to_owned(),
        device: "COMPUTER".to_owned(),
        location: "main".to_owned(),
        root_password: String::new(),
        library_state: String::new(),
        services: vec![FixtureService {
            service: "smtp".to_owned(),
            internal_port: 10_025,
            public_port: Some(10_025),
            oldest_library: false,
        }],
    }];

    targets.extend((0..npc_computers).map(|index| FixtureTarget {
        name: format!("npc{index}"),
        device: "COMPUTER".to_owned(),
        location: "main".to_owned(),
        root_password: String::new(),
        library_state: String::new(),
        services: Vec::new(),
    }));

    client
        .create_fixture_network("MailServices", "flat", false, targets)
        .await
        .expect("the mail fixture is created")
}

pub fn find_fixture_target<'a>(
    network: &'a FixtureNetworkReply,
    name: &str,
) -> &'a FixtureTargetReply {
    network
        .targets
        .iter()
        .find(|target| target.name == name)
        .unwrap_or_else(|| panic!("the fixture has target {name}"))
}

pub async fn join_fixture(client: &TestClient, network: &FixtureNetworkReply) -> NetworkSnapshot {
    join_network(client, &network.public_ip).await;

    client.network_state().await.expect("the fixture is read")
}

pub async fn join_network(client: &TestClient, public_ip: &str) {
    let connection = client
        .connect_network(public_ip)
        .await
        .expect("the player connects over Wi-Fi");

    assert!(connection.is_connected, "{}", connection.error);
}

pub async fn read_kernel_content(client: &TestClient) -> String {
    let network = client.network_state().await.expect("the network is read");

    network
        .nodes
        .iter()
        .find_map(|node| match &node.node {
            LanNodeKind::Router(router) if node.parent.is_none() => {
                Some(router.kernel_content.clone())
            }
            _ => None,
        })
        .expect("the main router is in the network")
}

pub fn find_devices_above(network: &NetworkSnapshot, local_ip: &str) -> Vec<String> {
    let mut index = network
        .nodes
        .iter()
        .position(|node| node.local_ip == local_ip && matches!(node.node, LanNodeKind::Computer(_)))
        .unwrap_or_else(|| panic!("the network has a computer at {local_ip}"));
    let mut devices = Vec::new();

    while let Some(parent) = network.nodes[index].parent {
        index = parent as usize;

        let node = &network.nodes[index];

        if node.parent.is_some() && matches!(node.node, LanNodeKind::Router(_)) {
            devices.push(node.local_ip.clone());
        }
    }

    devices
}
