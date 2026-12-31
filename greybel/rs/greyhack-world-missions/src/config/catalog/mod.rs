//! Grey Hack `MissionGen.missions` (the `MissionHidden`, `MissionKarma`, `MissionKarmaBlack`, `MissionKarmaWhite`
//! and `MissionZeroDay` texts) and `MissionConfig.Mission(Mission, Random)`.

mod raw;

use std::sync::LazyLock;

use greyhack_behaviour::{MissionKind, Word};
use greyhack_world_assets::MissionList;
use mono_random::Random;

use crate::model::{Mission, PreGenNpc};
use crate::tags::{generate_first_name, generate_word};

pub struct MissionCatalog {
    missions: Vec<Mission>,
}

impl MissionCatalog {
    pub fn find(kind: MissionKind) -> Option<&'static Self> {
        static SECRET: LazyLock<MissionCatalog> =
            LazyLock::new(|| MissionCatalog::read(MissionList::Secret, MissionKind::Secret));
        static GREY: LazyLock<MissionCatalog> =
            LazyLock::new(|| MissionCatalog::read(MissionList::Grey, MissionKind::Grey));
        static BLACK: LazyLock<MissionCatalog> =
            LazyLock::new(|| MissionCatalog::read(MissionList::Black, MissionKind::Black));
        static WHITE: LazyLock<MissionCatalog> =
            LazyLock::new(|| MissionCatalog::read(MissionList::White, MissionKind::White));
        static ZERO_DAY: LazyLock<MissionCatalog> =
            LazyLock::new(|| MissionCatalog::read(MissionList::ZeroDay, MissionKind::ZeroDay));

        match kind {
            MissionKind::Secret => Some(&SECRET),
            MissionKind::Grey => Some(&GREY),
            MissionKind::Black => Some(&BLACK),
            MissionKind::White => Some(&WHITE),
            MissionKind::ZeroDay => Some(&ZERO_DAY),
            _ => None,
        }
    }

    fn read(list: MissionList, kind: MissionKind) -> Self {
        let missions: Vec<raw::RawMission> =
            serde_json::from_str(list.text()).expect("the bundled authored missions are valid");

        Self {
            missions: missions
                .into_iter()
                .map(|mission| mission.into_mission(kind))
                .collect(),
        }
    }

    pub fn len(&self) -> usize {
        self.missions.len()
    }

    pub fn is_empty(&self) -> bool {
        self.missions.is_empty()
    }

    /// Grey Hack `MissionGen.GetMission` before `SplitMission` (`MissionConfig.Mission(Mission, Random)`).
    pub fn instantiate(&self, index: usize, random: &mut Random) -> Option<Mission> {
        let template = self.missions.get(index)?;
        let mut mission = Mission {
            pre_gen_npcs: Vec::new(),
            ..template.clone()
        };

        for template_npc in &template.pre_gen_npcs {
            let mut npc = draw_npc(template_npc, random);

            while mission
                .pre_gen_npcs
                .iter()
                .any(|existing_npc| existing_npc.surname == npc.surname)
            {
                npc.surname = generate_word(Word::Surname, random);
            }

            mission.pre_gen_npcs.push(npc);
        }

        Some(mission)
    }
}

/// Grey Hack `PreGenNpc.PreGenNpc(Random, PreGenNpc)`.
fn draw_npc(original: &PreGenNpc, random: &mut Random) -> PreGenNpc {
    let name = generate_first_name(random);
    let surname = generate_word(Word::Surname, random);
    let forced_pass = original
        .is_forced_pass
        .then(|| generate_word(Word::Password, random));

    PreGenNpc {
        name,
        surname,
        is_victim: original.is_victim,
        is_guilty: original.is_guilty,
        is_forced_pass: original.is_forced_pass,
        forced_pass,
    }
}
