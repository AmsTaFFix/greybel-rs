//! Grey Hack missions (`MissionConfig.Mission`, `ProcMissionBuilder`) without world state.

mod builder;
mod config;
mod content;
mod dump;
mod group;
mod model;
mod placement;
mod tags;

pub use config::{Archetype, MissionCatalog, ProcMissionsConfig, Source};
pub use content::{
    ComputerContent, MissionContext, MissionFile, MissionMail, build_computer_content,
    build_router_log, derive_seed_from_ip,
};
pub use dump::build_mission_json;
pub use group::{
    GroupMission, build_group_mission, derive_mission_seed, resolve_procedural_source,
};
pub use model::{
    ComputerMission, FileItem, FirewallAction, FirewallItem, FirewallMatch, ItemKind, Mission,
    MissionItem, PreGenNpc, TagMap,
};
pub use placement::{
    Assignment, MissionPlacement, MissionRequest, assign_computers, find_mission_request,
};

#[cfg(test)]
#[path = "tests/lib.rs"]
mod tests;
