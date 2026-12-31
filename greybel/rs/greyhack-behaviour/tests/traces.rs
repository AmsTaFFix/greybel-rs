use greyhack_behaviour::{
    LogAction, NetworkKind, SystemLog, calculate_active_trace_seconds,
    calculate_passive_trace_delay_ms, is_trace_trigger,
};

#[test]
fn should_trace_shells_removals_and_downloads_on_sensitive_networks() {
    for kind in [
        NetworkKind::Police,
        NetworkKind::Bank,
        NetworkKind::HackShop,
        NetworkKind::Neurobox,
    ] {
        for action in [LogAction::Shell, LogAction::Remove, LogAction::Download] {
            assert!(is_trace_trigger(kind, 1, action), "{kind:?} {action:?}");
        }

        assert!(!is_trace_trigger(kind, 1, LogAction::Open));
        assert!(!is_trace_trigger(kind, 1, LogAction::Upload));
    }
}

#[test]
fn should_trace_removals_and_downloads_elsewhere_and_shells_of_a_skilled_administrator() {
    assert!(is_trace_trigger(
        NetworkKind::Supermarket,
        1,
        LogAction::Remove
    ));
    assert!(is_trace_trigger(
        NetworkKind::Supermarket,
        1,
        LogAction::Download
    ));
    assert!(!is_trace_trigger(
        NetworkKind::Supermarket,
        7,
        LogAction::Shell
    ));
    assert!(is_trace_trigger(
        NetworkKind::Supermarket,
        8,
        LogAction::Shell
    ));
    assert!(!is_trace_trigger(
        NetworkKind::Supermarket,
        8,
        LogAction::Bounce
    ));
}

#[test]
fn should_trace_only_removals_on_residential_networks_with_a_skilled_administrator() {
    assert!(!is_trace_trigger(
        NetworkKind::Residential,
        4,
        LogAction::Remove
    ));
    assert!(is_trace_trigger(
        NetworkKind::Residential,
        5,
        LogAction::Remove
    ));
    assert!(!is_trace_trigger(
        NetworkKind::Residential,
        5,
        LogAction::Download
    ));
    assert!(!is_trace_trigger(
        NetworkKind::Residential,
        7,
        LogAction::Shell
    ));
    assert!(is_trace_trigger(
        NetworkKind::Residential,
        8,
        LogAction::Shell
    ));
}

#[test]
fn should_last_longer_with_more_bounces_and_a_less_skilled_administrator() {
    assert_eq!(calculate_active_trace_seconds(1, 9), 100.0);
    assert_eq!(calculate_active_trace_seconds(3, 10), 270.0);
    assert!(calculate_active_trace_seconds(1, 1) > calculate_active_trace_seconds(1, 2));
    assert_eq!(calculate_passive_trace_delay_ms(9), 100_000);
    assert_eq!(calculate_passive_trace_delay_ms(0), 900_000);
}

#[test]
fn should_find_the_first_bounce_entry_of_the_player_and_their_token() {
    let entry = |bounce: &str, player: &str, token: &str| {
        format!(
            r#"{{"action":4,"ip":"{bounce}-origin","puerto":0,"fecha":"","file":"","bounceIp":"{bounce}","playerNetID":"{player}","tutorial":false,"tokenTrace":"{token}"}}"#
        )
    };
    let content = format!(
        r#"{{"contentLog":[{},{},{}]}}"#,
        entry("1.1.1.1", "other", "t"),
        entry("1.1.1.1", "me", "old"),
        entry("1.1.1.1", "me", "t")
    );
    let log = SystemLog::parse(&content).expect("a log");

    let found_entry = log
        .find_initial_bounce("1.1.1.1", "me", "t")
        .expect("an entry");

    assert_eq!(found_entry.token_trace, "t");
    assert_eq!(found_entry.player_net_id, "me");
    assert!(log.find_initial_bounce("2.2.2.2", "me", "t").is_none());
}
