use serde_json::json;

use crate::support::{Client, create_options, run};

#[test]
fn should_describe_the_world_its_networks_and_computers() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (overview, _) = client.call("world", json!({ "limit": 3 })).await;
        let (network, _) = client.call("world", json!({ "ip": "1.1.1.1" })).await;
        let (computer, _) = client
            .call(
                "world",
                json!({ "ip": "1.1.1.1", "lan_ip": "192.168.0.2", "limit": 5 }),
            )
            .await;

        assert!(
            overview.contains(
                "Player: computer test, public IP 1.1.1.1, LAN IP 192.168.0.2, user test"
            ),
            "{overview}"
        );
        assert!(overview.contains("\n  1.1.1.1"), "{overview}");
        assert!(network.starts_with("Network 1.1.1.1: router "), "{network}");
        assert!(network.contains("\nDevices:\n"), "{network}");
        assert!(
            computer.starts_with("Computer test at 192.168.0.2 in 1.1.1.1\nUsers: root, "),
            "{computer}"
        );
        assert!(
            computer.contains("Files below / (at most 5):\n  /"),
            "{computer}"
        );
    });
}

#[test]
fn should_list_the_files_below_a_folder_of_the_players_computer() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let (files, is_error) = client.call("world", json!({ "path": "/etc" })).await;
        let (missing, _) = client
            .call("world", json!({ "path": "/nothing/here" }))
            .await;

        assert!(!is_error, "{files}");
        assert!(
            files.starts_with("Files below /etc (at most 30):\n  /etc/"),
            "{files}"
        );
        assert!(
            missing.contains("There is no file or folder at /nothing/here."),
            "{missing}"
        );
    });
}

#[test]
fn should_list_and_delete_world_save_files() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let (empty, is_error) = client.call("world", json!({ "action": "list" })).await;

        assert!(!is_error, "{empty}");
        assert!(!empty.contains("mcp-world"), "{empty}");

        let (inspection, is_error) = client
            .call("world", json!({ "seed": "mcp-world", "limit": 1 }))
            .await;

        assert!(!is_error, "{inspection}");

        let (list_result, is_error) = client.call("world", json!({ "action": "list" })).await;

        assert!(!is_error, "{list_result}");
        assert!(list_result.contains("mcp-world"), "{list_result}");
        assert!(list_result.contains("yes"), "{list_result}");

        let (delete_rejection, is_error) = client
            .call("world", json!({ "action": "delete", "seed": "mcp-world" }))
            .await;

        assert!(is_error, "{delete_rejection}");
        assert!(
            delete_rejection.contains("is running"),
            "{delete_rejection}"
        );

        let (delete_result, is_error) = client
            .call(
                "world",
                json!({ "action": "delete", "seed": "mcp-world", "stop": true }),
            )
            .await;

        assert!(!is_error, "{delete_result}");
        assert!(delete_result.contains("mcp-world"), "{delete_result}");

        let (empty, is_error) = client.call("world", json!({ "action": "list" })).await;

        assert!(!is_error, "{empty}");
        assert!(!empty.contains("mcp-world"), "{empty}");
    });
}
