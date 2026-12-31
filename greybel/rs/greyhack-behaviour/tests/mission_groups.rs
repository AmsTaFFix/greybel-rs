use greyhack_behaviour::{
    MissionKind, draw_group_for_mission, find_ip_group, is_group_reserved_ip,
    select_mission_for_group,
};

use crate::support::mission_groups::create_world_seed;

#[test]
fn should_give_every_address_of_a_group_the_same_group() {
    let seed = create_world_seed();
    let group = find_ip_group(&seed, "93.18.201.7").unwrap();

    assert!(!group.is_empty() && group.len() <= 10);
    assert!(group.iter().all(|address| !is_group_reserved_ip(address)));

    for address in &group {
        assert_eq!(find_ip_group(&seed, address).unwrap(), group);
    }
}

#[test]
fn should_reject_an_invalid_address() {
    assert_eq!(find_ip_group(&create_world_seed(), "not an address"), None);
    assert_eq!(select_mission_for_group(&create_world_seed(), &[]), None);
}

#[test]
fn should_find_a_group_of_each_mission_of_a_kind() {
    let seed = create_world_seed();

    for kind in [MissionKind::Procedural, MissionKind::PoliceProcedural] {
        for index in 0..kind.count() {
            let group = draw_group_for_mission(&seed, kind, index, 7_000_000 + index).unwrap();

            assert_eq!(select_mission_for_group(&seed, &group), Some((kind, index)));
        }
    }
}

#[test]
fn should_refuse_a_mission_index_beyond_the_kind() {
    let seed = create_world_seed();

    assert_eq!(
        draw_group_for_mission(&seed, MissionKind::Procedural, 3, 0),
        None
    );
}

#[test]
fn should_only_give_zero_day_groups_of_four_addresses() {
    let group = draw_group_for_mission(&create_world_seed(), MissionKind::ZeroDay, 0, 123).unwrap();

    assert!(group.len() >= 4);
}

#[test]
fn should_search_from_the_start_group_number() {
    let seed = create_world_seed();
    let first = draw_group_for_mission(&seed, MissionKind::Procedural, 0, 5).unwrap();
    let again = draw_group_for_mission(&seed, MissionKind::Procedural, 0, 5).unwrap();

    assert_eq!(first, again);
}
