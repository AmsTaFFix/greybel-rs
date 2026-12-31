use greyhack_behaviour::has_firewall_permission;

use crate::support::firewall::create_rule;

#[test]
fn should_block_a_port_matching_a_deny_rule() {
    let rules = vec![create_rule(false, Some(22))];
    let permission_results = (
        has_firewall_permission(true, &rules, "1.1.1.1", 22, "192.168.0.2"),
        has_firewall_permission(true, &rules, "1.1.1.1", 80, "192.168.0.2"),
    );

    assert_eq!(permission_results, (false, true));
}

#[test]
fn should_let_an_allow_rule_override_a_matching_deny_rule() {
    let rules = vec![create_rule(false, Some(22)), create_rule(true, Some(22))];

    assert!(has_firewall_permission(
        true,
        &rules,
        "1.1.1.1",
        22,
        "192.168.0.2"
    ));
}

#[test]
fn should_allow_connections_when_the_firewall_is_disabled() {
    let rules = vec![create_rule(false, None)];

    assert!(has_firewall_permission(
        false,
        &rules,
        "1.1.1.1",
        22,
        "192.168.0.2"
    ));
}
