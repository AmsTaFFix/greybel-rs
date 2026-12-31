use greyhack_behaviour::{MissionKind, select_mission_for_group};
use greyhack_world_missions::{
    Source, build_group_mission, build_mission_json, derive_mission_seed, resolve_procedural_source,
};

use crate::support::{MISSION_KINDS, create_group, create_seed};

#[test]
fn should_give_every_group_of_every_kind_its_mission() {
    for kind in MISSION_KINDS {
        for index in 0..kind.count() {
            let group = create_group(kind, index);
            let mission = build_group_mission(&create_seed(), &group, kind, index, true)
                .unwrap_or_else(|| panic!("mission {index} of {}", kind.name()));

            assert_eq!(
                select_mission_for_group(&create_seed(), &group),
                Some((kind, index))
            );
            assert_eq!(mission.kind, kind);
            assert_eq!(mission.seed, derive_mission_seed(&create_seed(), &group));
            assert!(!mission.parts.is_empty());
            assert!(mission.parts.iter().all(|part| part.kind == kind));
            assert!(mission.parts.len() <= group.len());
            assert!(
                mission
                    .parts
                    .iter()
                    .all(|part| part.reward_tier == -1 && !part.computers.is_empty())
            );
        }
    }
}

#[test]
fn should_give_the_same_mission_for_the_same_group() {
    for kind in MISSION_KINDS {
        let group = create_group(kind, 0);

        assert_eq!(
            build_group_mission(&create_seed(), &group, kind, 0, true),
            build_group_mission(&create_seed(), &group, kind, 0, true)
        );
    }
}

#[test]
fn should_split_an_authored_mission_by_the_network_of_its_computers() {
    let group = create_group(MissionKind::Secret, 3);
    let mission =
        build_group_mission(&create_seed(), &group, MissionKind::Secret, 3, false).unwrap();

    assert_eq!(mission.parts.len(), 3);

    for (network, part) in mission.parts.iter().enumerate() {
        assert!(
            part.computers
                .iter()
                .all(|computer| computer.computer_index_net
                    == i32::try_from(network).expect("value fits the target integer type"))
        );
    }
}

#[test]
fn should_only_make_a_zero_day_mission_while_the_rumor_is_open() {
    let group = create_group(MissionKind::ZeroDay, 0);

    assert!(group.len() >= 4);
    assert!(build_group_mission(&create_seed(), &group, MissionKind::ZeroDay, 0, false).is_none());
    assert!(build_group_mission(&create_seed(), &group, MissionKind::ZeroDay, 0, true).is_some());
    assert!(
        build_group_mission(&create_seed(), &group[..3], MissionKind::ZeroDay, 0, true).is_none()
    );
}

#[test]
fn should_make_no_mission_for_a_group_without_one() {
    let group = create_group(MissionKind::Grey, 0);

    assert!(build_group_mission(&create_seed(), &group, MissionKind::NoMission, 0, true).is_none());
    assert!(build_group_mission(&create_seed(), &group, MissionKind::Grey, 3, true).is_none());
}

#[test]
fn should_draw_procedural_and_authored_missions_from_the_seed_of_the_group() {
    let group = create_group(MissionKind::Black, 1);

    assert_ne!(
        build_group_mission(&create_seed(), &group, MissionKind::Black, 1, true),
        build_group_mission(&create_seed(), &group, MissionKind::Black, 2, true)
    );
    assert_eq!(
        resolve_procedural_source(MissionKind::PoliceProcedural),
        Source::Police
    );
    assert_eq!(
        resolve_procedural_source(MissionKind::Procedural),
        Source::Hackshop
    );
}

#[test]
fn should_dump_the_mission_of_every_kind() {
    for kind in MISSION_KINDS {
        let group = create_group(kind, 0);
        let json = build_mission_json(&create_seed(), &group, kind, 0).expect("a mission");

        assert_eq!(json["missionType"], kind.name());
        assert!(
            json["parts"]
                .as_array()
                .is_some_and(|parts| !parts.is_empty())
        );
    }
}
