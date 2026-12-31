use greyhack_behaviour::MissionKind;
use greyhack_world_missions::{ItemKind, MissionCatalog};
use mono_random::Random;

use crate::support::LISTED_MISSION_KINDS;

#[test]
fn should_hold_the_number_of_missions_the_game_counts_for_each_kind() {
    let lengths: Vec<(usize, u32)> = LISTED_MISSION_KINDS
        .iter()
        .map(|kind| (MissionCatalog::find(*kind).unwrap().len(), kind.count()))
        .collect();

    assert!(lengths.iter().all(|(length, count)| {
        u32::try_from(*length).expect("value fits the target integer type") == *count
    }));
}

#[test]
fn should_not_author_the_other_kinds() {
    for kind in [
        MissionKind::Procedural,
        MissionKind::PoliceProcedural,
        MissionKind::NoMission,
    ] {
        assert!(MissionCatalog::find(kind).is_none());
    }
}

#[test]
fn should_read_every_kind_of_item_the_game_authors() {
    let mut item_kind_presence = [false; 6];

    for kind in LISTED_MISSION_KINDS {
        let missions = MissionCatalog::find(kind).unwrap();

        for index in 0..missions.len() {
            let mission = missions.instantiate(index, &mut Random::new(1)).unwrap();

            for item in mission
                .computers
                .iter()
                .flat_map(|computer| &computer.items)
            {
                let item_kind_index = match item.kind {
                    ItemKind::ChatLog { .. } => 0,
                    ItemKind::Mails { .. } => 1,
                    ItemKind::SystemLog { .. } => 2,
                    ItemKind::TextFile(_) => 3,
                    ItemKind::Service { .. } => 4,
                    ItemKind::Firewall(_) => 5,
                };

                item_kind_presence[item_kind_index] = true;
            }
        }
    }

    assert_eq!(item_kind_presence, [true; 6]);
}

#[test]
fn should_keep_the_kind_a_mission_sets_for_its_network() {
    let secret_catalog = MissionCatalog::find(MissionKind::Secret).unwrap();
    let kinds: Vec<_> = (0..secret_catalog.len())
        .flat_map(|index| {
            secret_catalog
                .instantiate(index, &mut Random::new(1))
                .unwrap()
                .computers
        })
        .filter_map(|computer| computer.network_kind)
        .collect();

    assert_eq!(kinds.len(), 4);
    assert!(
        kinds
            .iter()
            .all(|kind| *kind == greyhack_behaviour::NetworkKind::Residential)
    );
}

#[test]
fn should_draw_the_npcs_of_a_copy_from_the_random_it_is_given() {
    for kind in LISTED_MISSION_KINDS {
        let missions = MissionCatalog::find(kind).unwrap();

        for index in 0..missions.len() {
            let first_mission = missions.instantiate(index, &mut Random::new(7)).unwrap();
            let repeated_mission = missions.instantiate(index, &mut Random::new(7)).unwrap();
            let reseeded_mission = missions.instantiate(index, &mut Random::new(8)).unwrap();

            assert_eq!(first_mission, repeated_mission);
            assert_eq!(first_mission.kind, kind);

            if !first_mission.pre_gen_npcs.is_empty() {
                assert_ne!(first_mission.pre_gen_npcs, reseeded_mission.pre_gen_npcs);
            }

            for (npc_index, npc) in first_mission.pre_gen_npcs.iter().enumerate() {
                assert!(!npc.name.is_empty() && !npc.surname.is_empty());
                assert_eq!(npc.forced_pass.is_some(), npc.is_forced_pass);
                assert!(
                    first_mission.pre_gen_npcs[..npc_index]
                        .iter()
                        .all(|earlier_npc| earlier_npc.surname != npc.surname)
                );
            }
        }
    }
}

#[test]
fn should_not_make_a_mission_the_list_does_not_hold() {
    let missions = MissionCatalog::find(MissionKind::ZeroDay).unwrap();

    assert!(missions.instantiate(1, &mut Random::new(1)).is_none());
}
