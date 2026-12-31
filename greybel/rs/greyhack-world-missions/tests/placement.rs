use greyhack_behaviour::{FirewallRule, MissionKind, NetworkKind};
use greyhack_world_missions::{
    Assignment, ItemKind, MissionRequest, assign_computers, find_mission_request,
};

use crate::support::{
    build_placement, collect_requests, create_group, create_seed, select_request,
};

#[test]
fn should_find_a_part_for_the_networks_of_the_group_the_mission_covers() {
    for kind in [MissionKind::Secret, MissionKind::Grey, MissionKind::ZeroDay] {
        let group = create_group(kind, 0);
        let requests = collect_requests(kind, 0, true);

        assert!(!requests.is_empty() && requests.len() <= group.len());

        for (request_index, request) in requests.iter().enumerate() {
            assert_eq!(request.index, request_index);
            assert_eq!(request.group, group);
            assert_eq!(request.kind(), kind);
        }

        assert!(
            find_mission_request(&create_seed(), &group[0], false).is_some()
                || kind == MissionKind::ZeroDay
        );
    }
}

#[test]
fn should_make_a_chain_of_the_later_networks_and_of_procedural_and_hidden_missions() {
    let secret_requests = collect_requests(MissionKind::Secret, 3, true);
    let grey = collect_requests(MissionKind::Grey, 0, true);
    let zero_day = collect_requests(MissionKind::ZeroDay, 0, true);
    let procedural = collect_requests(MissionKind::Procedural, 0, true);

    assert!(secret_requests.iter().all(MissionRequest::is_chain));
    assert!(!grey[0].is_chain());
    assert!(grey[1..].iter().all(MissionRequest::is_chain));
    assert!(!zero_day[0].is_chain());
    assert!(
        zero_day[1..]
            .iter()
            .all(MissionRequest::needs_reachable_computers)
    );
    assert!(!zero_day[0].needs_reachable_computers());
    assert!(procedural[0].is_chain());
    assert!(
        !secret_requests
            .iter()
            .any(MissionRequest::needs_reachable_computers)
    );
}

#[test]
fn should_let_only_the_first_network_pick_with_its_own_generator() {
    let requests = collect_requests(MissionKind::Grey, 2, true);

    assert!(requests[0].uses_network_generator());
    assert!(
        requests[1..]
            .iter()
            .all(|request| !request.uses_network_generator())
    );
}

#[test]
fn should_set_the_kind_of_a_later_network_from_its_first_computer() {
    let grey = collect_requests(MissionKind::Grey, 2, true);

    assert_eq!(grey[0].network_kind(), None);
    assert_eq!(grey[1].network_kind(), Some(NetworkKind::Neurobox));

    let secret_network_kinds: Vec<Option<NetworkKind>> = (0..10)
        .flat_map(|index| collect_requests(MissionKind::Secret, index, true))
        .map(|request| request.network_kind())
        .collect();

    assert!(
        secret_network_kinds
            .iter()
            .flatten()
            .all(|kind| *kind == NetworkKind::Residential)
    );
}

#[test]
fn should_pick_each_computer_once_and_remember_the_npcs_it_placed() {
    for index in 0..10 {
        for request in collect_requests(MissionKind::Secret, index, true) {
            let count = request.part.computers.len();
            let placement = build_placement(request);
            let mut addresses: Vec<&str> = placement
                .assignments
                .iter()
                .map(|assignment| assignment.local_ip.as_str())
                .collect();

            assert_eq!(addresses.len(), count);

            addresses.sort_unstable();
            addresses.dedup();

            assert_eq!(addresses.len(), count);

            let mut placed_npc_indices = Vec::new();

            for Assignment {
                computer_index,
                replacement_draw,
                npc_in_lan,
                ..
            } in &placement.assignments
            {
                let npc = placement.request.part.computers[*computer_index].clone_npc_pc_idx;

                assert_eq!(replacement_draw.is_some(), npc >= 0);
                assert_eq!(*npc_in_lan, npc >= 0 && placed_npc_indices.contains(&npc));

                if npc >= 0 {
                    placed_npc_indices.push(npc);
                }
            }
        }
    }
}

#[test]
fn should_pick_the_same_computers_from_the_seed_of_the_mission() {
    let request = select_request(MissionKind::Secret, 3, 1);
    let available_local_ips: Vec<String> = (2..30).map(|host| format!("10.0.0.{host}")).collect();

    assert_eq!(
        assign_computers(&request, available_local_ips.clone(), |_| 0),
        assign_computers(&request, available_local_ips, |_| 5)
    );
}

#[test]
fn should_add_the_firewall_rules_of_a_chain_after_each_computer() {
    let mut has_firewall_rules = false;

    for index in 0..10 {
        for request in collect_requests(MissionKind::Secret, index, true) {
            let firewall_counts: Vec<usize> = request
                .part
                .computers
                .iter()
                .map(|computer| {
                    computer
                        .items
                        .iter()
                        .filter(|item| matches!(item.kind, ItemKind::Firewall(_)))
                        .count()
                })
                .collect();
            let mut expected_rule_count = 0;
            let mut pending_rule_count = 0;

            for count in &firewall_counts {
                pending_rule_count += count;
                expected_rule_count += pending_rule_count;
            }

            let rules: Vec<FirewallRule> = build_placement(request).firewall_rules();

            assert_eq!(rules.len(), expected_rule_count);
            has_firewall_rules |= !rules.is_empty();
        }
    }

    assert!(has_firewall_rules);
}

#[test]
fn should_give_no_firewall_rules_to_a_network_that_is_not_a_chain() {
    let request = select_request(MissionKind::Grey, 0, 0);

    assert!(build_placement(request).firewall_rules().is_empty());
}

#[test]
fn should_turn_firewall_items_into_rules_with_the_addresses_of_the_group() {
    let mut rules = Vec::new();

    for index in 0..10 {
        for request in collect_requests(MissionKind::Secret, index, true) {
            let group = request.group.clone();
            let placement = build_placement(request);

            for rule in placement.firewall_rules() {
                for address in rule.source.iter().chain(&rule.destination) {
                    assert!(group.contains(address));
                }

                rules.push(rule);
            }
        }
    }

    assert!(rules.iter().any(|rule| rule.port == Some(80) && rule.allow));
    assert!(
        rules
            .iter()
            .any(|rule| rule.port == Some(22) && !rule.allow)
    );
    assert!(rules.iter().any(|rule| rule.source.is_some()));
}
