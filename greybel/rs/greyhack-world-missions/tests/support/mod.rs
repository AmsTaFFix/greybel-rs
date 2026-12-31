use greyhack_behaviour::{MissionKind, WorldSeed, draw_group_for_mission};
use greyhack_world_missions::{
    MissionPlacement, MissionRequest, assign_computers, find_mission_request,
};

pub fn create_seed() -> WorldSeed {
    WorldSeed::new(b"missions of the game".to_vec())
}

pub fn create_group(kind: MissionKind, index: u32) -> Vec<String> {
    draw_group_for_mission(&create_seed(), kind, index, 1_000).expect("a group for the mission")
}

pub fn collect_requests(kind: MissionKind, index: u32, zero_day_open: bool) -> Vec<MissionRequest> {
    create_group(kind, index)
        .iter()
        .filter_map(|address| find_mission_request(&create_seed(), address, zero_day_open))
        .collect()
}

pub const LISTED_MISSION_KINDS: [MissionKind; 5] = [
    MissionKind::Secret,
    MissionKind::Grey,
    MissionKind::Black,
    MissionKind::White,
    MissionKind::ZeroDay,
];

pub const MISSION_KINDS: [MissionKind; 7] = [
    MissionKind::Secret,
    MissionKind::Grey,
    MissionKind::Black,
    MissionKind::White,
    MissionKind::ZeroDay,
    MissionKind::Procedural,
    MissionKind::PoliceProcedural,
];

pub fn select_request(kind: MissionKind, index: u32, network: usize) -> MissionRequest {
    collect_requests(kind, index, true).remove(network)
}

pub fn build_placement(request: MissionRequest) -> MissionPlacement {
    let available_local_ips: Vec<String> =
        (2..40).map(|host| format!("192.168.0.{host}")).collect();
    let assignments = assign_computers(&request, available_local_ips, |length| length / 2);

    MissionPlacement {
        local_ips: assignments
            .iter()
            .map(|assignment| assignment.local_ip.clone())
            .collect(),
        assignments,
        websites: Vec::new(),
        request,
    }
}
