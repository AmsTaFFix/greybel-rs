use greyhack_behaviour::{MissionKind, NetworkKind, derive_kind_for_ip, draw_group_for_mission};
use greyhack_world::{PlayerOptions, World};
use greyhack_world_core::ComputerId;

pub async fn create_mission_world(kind: MissionKind, index: u32) -> (World, Vec<String>) {
    create_mission_world_at(kind, index, 4_242).await
}

pub async fn create_mission_world_at(
    kind: MissionKind,
    index: u32,
    start: u32,
) -> (World, Vec<String>) {
    let world = World::from_seed("procedural missions", &PlayerOptions::default())
        .await
        .unwrap();
    let group = draw_group_for_mission(&world.handle.world_seed(), kind, index, start).unwrap();

    if kind == MissionKind::ZeroDay {
        world.modules.routines.set_date("01/Feb/2000 - 06:00");
    }

    for address in &group {
        world.begin().await.unwrap();
        world
            .modules
            .creation
            .network_generation
            .router_or_generate(address)
            .await
            .unwrap();
        world.commit().await.unwrap();
    }

    (world, group)
}

pub async fn files(world: &World, computer: ComputerId) -> Vec<(String, String)> {
    let mut file_entries = Vec::new();
    let mut folders = vec![
        world
            .modules
            .core
            .files
            .lookup
            .find_root(computer)
            .await
            .unwrap()
            .unwrap(),
    ];

    while let Some(folder) = folders.pop() {
        for child in world
            .modules
            .core
            .files
            .lookup
            .list_children(&folder)
            .await
            .unwrap()
        {
            if child.is_folder() {
                folders.push(child);
            } else if let Some(data) = child.data() {
                file_entries.push((child.path.clone(), data.content.clone()));
            }
        }
    }

    file_entries
}

pub async fn network_files(world: &World, address: &str) -> Vec<(String, String)> {
    let Some(router) = world
        .modules
        .core
        .networks
        .routers
        .find_router_at(address)
        .await
        .unwrap()
    else {
        return Vec::new();
    };
    let mut all_files = Vec::new();

    for computer in world
        .modules
        .core
        .networks
        .topology
        .list_devices(router.id)
        .await
        .unwrap()
    {
        all_files.extend(files(world, computer).await);
    }

    all_files
}

pub fn shop_address(world: &World, kind: NetworkKind) -> String {
    (1..=250)
        .map(|third_octet| format!("93.18.{third_octet}.9"))
        .find(|address| derive_kind_for_ip(&world.handle.world_seed(), address) == kind)
        .expect("an address of the kind")
}

pub fn mission_file_names(
    mission: &serde_json::Value,
    network: usize,
) -> (Vec<String>, Vec<String>) {
    let mut home_file_names = Vec::new();
    let mut all_file_names = Vec::new();

    for computer in mission["parts"][network].as_array().into_iter().flatten() {
        for item in computer["items"].as_array().into_iter().flatten() {
            if item["type"] != 3 {
                continue;
            }

            let name = item["fileName"].as_str().unwrap_or_default().to_owned();

            if item["randomPath"] == true && item["isWeb"] != true && !name.is_empty() {
                home_file_names.push(name.clone());
            }

            all_file_names.push(name);
        }
    }

    (home_file_names, all_file_names)
}

pub const LISTED_MISSION_KINDS: [MissionKind; 5] = [
    MissionKind::Secret,
    MissionKind::Grey,
    MissionKind::Black,
    MissionKind::White,
    MissionKind::ZeroDay,
];
