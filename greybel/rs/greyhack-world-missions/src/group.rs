//! Grey Hack `MissionGen.GetMission`, `MissionGen.GetProceduralMission`, `NetworkLan.ConfigureMissions`.

use greyhack_behaviour::{MissionKind, WorldSeed};
use mono_random::Random;

use crate::builder::build_mission;
use crate::config::{MissionCatalog, ProcMissionsConfig, Source};
use crate::model::Mission;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupMission {
    pub kind: MissionKind,
    /// Grey Hack `MissionGen.GetMissionSeed`.
    pub seed: i32,
    /// Grey Hack `MissionGen.SplitMission`.
    pub parts: Vec<Mission>,
}

/// Grey Hack `MissionGen.GetProceduralSource`.
pub fn resolve_procedural_source(kind: MissionKind) -> Source {
    if kind == MissionKind::PoliceProcedural {
        Source::Police
    } else {
        Source::Hackshop
    }
}

/// Grey Hack `NetworkLan.ConfigureMissions`; `zero_day_open` is `ZeroDaySystem.IsRumorTime`.
pub fn build_group_mission(
    seed: &WorldSeed,
    group: &[String],
    kind: MissionKind,
    index: u32,
    zero_day_open: bool,
) -> Option<GroupMission> {
    if kind == MissionKind::NoMission
        || kind == MissionKind::ZeroDay && !(zero_day_open && group.len() >= 4)
    {
        return None;
    }

    let mission_seed = derive_mission_seed(seed, group);
    let mut random = Random::new(mission_seed);
    let mission = if kind.is_procedural() {
        let (mission, _) = build_mission(
            ProcMissionsConfig::game(),
            &mut random,
            group.len(),
            resolve_procedural_source(kind),
        )
        .ok()?;

        Mission { kind, ..mission }
    } else {
        MissionCatalog::find(kind)?.instantiate(usize::try_from(index).ok()?, &mut random)?
    };

    Some(GroupMission {
        kind,
        seed: mission_seed,
        parts: mission.split(),
    })
}

/// `MissionGen.GetMissionSeed`.
pub fn derive_mission_seed(seed: &WorldSeed, group: &[String]) -> i32 {
    seed.derive_int(
        "mission-seed-v1",
        &group.iter().map(String::as_str).collect::<Vec<_>>(),
    )
}
