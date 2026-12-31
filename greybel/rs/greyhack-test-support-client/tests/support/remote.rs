use greyhack_behaviour::Reward;
use greyhack_test_support_client::TestClient;
use greyhack_test_support_client::protocol::test_support::{
    FixtureNetworkReply, LanNodeKind, NetworkSnapshot,
};

use super::game::{find_fixture_target, join_network};
use super::parity::collect_game_outcomes;

pub fn build_program_on_computer_script(
    address: &str,
    port: u16,
    root_password: &str,
    name: &str,
    source: &str,
) -> String {
    let source = format_script_string(source);

    format!(
        "remote = get_shell.connect_service(\"{address}\", {port}, \"root\", \"{root_password}\"); pc = remote.host_computer; pc.touch(\"/root\", \"{name}.src\"); pc.File(\"/root/{name}.src\").set_content({source}); remote.build(\"/root/{name}.src\", \"/root\"); print remote.launch(\"/root/{name}\")"
    )
}

pub struct ServiceAccount {
    pub address: String,
    pub port: u16,
    pub root_password: String,
    pub user: String,
    pub password: String,
}

pub fn build_fixture_account(
    network: &FixtureNetworkReply,
    target: &str,
    service: &str,
    public: bool,
) -> ServiceAccount {
    let target = find_fixture_target(network, target);
    let service = target
        .services
        .iter()
        .find(|candidate| candidate.service == service)
        .unwrap_or_else(|| panic!("the fixture target has {service}"));

    ServiceAccount {
        address: if public {
            network.public_ip.clone()
        } else {
            target.local_ip.clone()
        },
        port: if public {
            service.public_port.expect("the fixture service is public")
        } else {
            service.internal_port
        },
        root_password: target.root_password.clone(),
        user: target.user.clone(),
        password: target.password.clone(),
    }
}

pub fn find_forwarded_service(snapshot: &NetworkSnapshot, service: &str) -> Option<u16> {
    snapshot.nodes.iter().find_map(|node| {
        let LanNodeKind::Router(router) = &node.node else {
            return None;
        };

        node.parent
            .is_none()
            .then(|| {
                router
                    .ports
                    .iter()
                    .find(|port| port.service == service && !port.is_closed)
                    .map(|port| port.number)
            })
            .flatten()
    })
}

pub fn format_script_string(source: &str) -> String {
    let lines: Vec<String> = source
        .split('\n')
        .map(|line| format!("\"{}\"", line.replace('"', "\"\"")))
        .collect();

    // A string literal ends at its line (`Lexer.Dequeue`), so the lines are joined with `char(10)`.
    format!("({})", lines.join(" + char(10) + "))
}

pub async fn create_rshell_server_network(client: &TestClient, kind: &str) -> NetworkSnapshot {
    let network = client.spawn_network(kind).await.unwrap();

    create_rshell_server_network_at(client, &network.public_ip).await
}

pub async fn create_rshell_server_network_at(
    client: &TestClient,
    public_ip: &str,
) -> NetworkSnapshot {
    join_network(client, public_ip).await;
    client
        .install_library(
            "",
            "librshell.so",
            u8::try_from(Reward::Shell.code()).unwrap(),
        )
        .await
        .unwrap();

    let pre_install_snapshot = client.network_state().await.unwrap();

    client
        .allow_firewall(&pre_install_snapshot.nodes[0].local_ip)
        .await
        .unwrap();

    let install_script = format!(
        "root = get_shell(\"root\", \"test\"); pc = root.host_computer; pc.touch(\"/root\", \"rshell-install.src\"); pc.File(\"/root/rshell-install.src\").set_content({}); root.build(\"/root/rshell-install.src\", \"/root\"); root.launch(\"/root/rshell-install\")",
        format_script_string("rshell = include_lib(\"/lib/librshell.so\"); rshell.install_service")
    );

    collect_game_outcomes(client, &[install_script.as_str()]).await;

    let installed_state = client.network_state().await.unwrap();
    let local_ip = installed_state
        .nodes
        .iter()
        .find_map(|node| match &node.node {
            LanNodeKind::Computer(computer) if computer.player => Some(node.local_ip.clone()),
            _ => None,
        })
        .expect("the player's LAN address");

    client.forward_rshell(&local_ip).await.unwrap();

    client.network_state().await.unwrap()
}
