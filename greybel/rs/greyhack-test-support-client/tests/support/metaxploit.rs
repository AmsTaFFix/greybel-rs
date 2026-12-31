use greyhack_behaviour::{Requirement, Reward};
use greyhack_test_support_client::protocol::test_support::{
    ComputerSnapshot, FixtureWeakness, FixtureWeaknessReply, LanNodeKind, NetworkSnapshot,
};
use greyhack_world_libraries::{Library, Weakness};

use super::mirror::parse_library;

pub fn find_player(snapshot: &NetworkSnapshot) -> &ComputerSnapshot {
    snapshot
        .nodes
        .iter()
        .find_map(|node| match &node.node {
            LanNodeKind::Computer(computer) if computer.player => Some(computer),
            _ => None,
        })
        .expect("the snapshot has the player computer")
}

pub fn collect_player_libraries(snapshot: &NetworkSnapshot) -> Vec<(String, Library)> {
    find_player(snapshot)
        .files
        .iter()
        .filter_map(|file| Some((file.path.clone(), parse_library(&file.content)?)))
        .collect()
}

pub fn find_computer_library(snapshot: &NetworkSnapshot, local_ip: &str, name: &str) -> Library {
    snapshot
        .nodes
        .iter()
        .find_map(|node| {
            if node.local_ip != local_ip {
                return None;
            }

            let LanNodeKind::Computer(computer) = &node.node else {
                return None;
            };
            let path = format!("/lib/{name}");

            computer
                .files
                .iter()
                .find(|file| file.path == path)
                .and_then(|file| parse_library(&file.content))
        })
        .expect("the mirrored computer has the library")
}

pub fn find_router_library(snapshot: &NetworkSnapshot, local_ip: &str) -> Library {
    snapshot
        .nodes
        .iter()
        .find_map(|node| {
            if node.local_ip != local_ip {
                return None;
            }

            let LanNodeKind::Router(router) = &node.node else {
                return None;
            };

            Some(parse_library(&router.kernel_content).unwrap_or_else(|| {
                panic!(
                    "the mirrored router at {local_ip} has no kernel library in {:?}",
                    router.kernel_content
                )
            }))
        })
        .expect("the snapshot has the router")
}

pub fn collect_router_libraries(snapshot: &NetworkSnapshot) -> Vec<(String, Library)> {
    snapshot
        .nodes
        .iter()
        .filter_map(|node| {
            let LanNodeKind::Router(router) = &node.node else {
                return None;
            };

            parse_library(&router.kernel_content).map(|library| (node.local_ip.clone(), library))
        })
        .collect()
}

pub fn build_fixture_weakness(
    reward: Reward,
    requirements: &[Requirement],
    user: &str,
    path_exist: &str,
) -> FixtureWeakness {
    FixtureWeakness {
        reward: u8::try_from(reward.code()).unwrap(),
        requirements: requirements
            .iter()
            .map(|requirement| u8::try_from(requirement.code()).unwrap())
            .collect(),
        user: user.to_owned(),
        path_exist: path_exist.to_owned(),
    }
}

pub fn resolve_fixture_reply_weakness<'a>(
    library: &'a Library,
    weakness: &'a FixtureWeaknessReply,
) -> (&'a str, &'a Weakness) {
    library
        .weakness(&weakness.zone_address, &weakness.unsec_value)
        .map(|matched_weakness| (weakness.zone_address.as_str(), matched_weakness))
        .expect("the mirrored library has the generated fixture weakness")
}

pub fn find_weakness(
    library: &Library,
    predicate: impl Fn(&Weakness) -> bool,
) -> Option<(&str, &Weakness)> {
    library.zones.iter().find_map(|zone| {
        zone.weaknesses
            .iter()
            .find(|weakness| predicate(weakness))
            .map(|weakness| (zone.address.as_str(), weakness))
    })
}

pub fn build_overflow_script(
    path: &str,
    target: Option<(&str, u16)>,
    address: &str,
    weakness: &Weakness,
    args: &str,
) -> String {
    let library_expression = match target {
        Some((ip, port)) => format!("mx.net_use(\"{ip}\", {port}).dump_lib"),
        None => format!("mx.load(\"{path}\")"),
    };

    format!(
        "mx = include_lib(\"/lib/metaxploit.so\"); lib = {library_expression}; result = lib.overflow(\"{address}\", \"{}\", \"{args}\"); print typeof(result)",
        weakness.unsec_value
    )
}
