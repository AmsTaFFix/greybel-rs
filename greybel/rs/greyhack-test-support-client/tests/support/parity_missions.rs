use greyhack_behaviour::{MissionKind, ServiceId};
use greyhack_test_support_client::TestClient;
use greyhack_world::World;
use greyhack_world_assets::{FileSystemLayout, NameList, content_file};
use serde_json::Value;

/// Replace bundled word lists before any name generation so subsequent seeded draws align with the game.
pub async fn use_game_word_lists(client: &TestClient) {
    let reply = client
        .query_word_lists()
        .await
        .expect("the game's name lists");
    let texts = reply.lists.iter().map(|list| {
        (
            NameList::from_resource(&list.name).expect("a name list of the game"),
            list.text.clone(),
        )
    });

    assert!(
        NameList::replace_texts(texts),
        "a name list was read before the game's lists were set"
    );
}

/// Normalize LAN addresses because each network generates them independently.
pub fn without_lan_addresses(text: &str) -> String {
    let mut result = String::new();
    let mut remainder = text;

    while !remainder.is_empty() {
        let candidate = ["10.0.", "172.16.", "192.168."]
            .iter()
            .filter_map(|prefix| remainder.find(prefix))
            .min();

        let Some(prefix_index) = candidate else {
            result.push_str(remainder);
            break;
        };

        result.push_str(&remainder[..prefix_index]);

        let tail = &remainder[prefix_index..];
        let length = tail
            .find(|c: char| !(c.is_ascii_digit() || c == '.'))
            .unwrap_or(tail.len());

        result.push_str("<lan>");
        remainder = &tail[length..];
    }

    result
}

pub struct WantedFile {
    name: String,
    folder: String,
    random_path: bool,
}

impl WantedFile {
    fn matches(&self, path: &str) -> bool {
        let folder = self.folder.trim_end_matches('/');
        let full_path = format!("{folder}/{}", self.name);

        if !self.random_path {
            return path == full_path;
        }

        path.strip_prefix("/home/")
            .and_then(|remainder| remainder.split_once('/'))
            .is_some_and(|(_, remainder)| format!("/{remainder}") == full_path)
    }
}

pub struct ObservedFile {
    pub path: String,
    pub owner: String,
    pub permissions: String,
    pub content: String,
    pub binary: bool,
}

pub fn collect_mission_files(mission: &Value, index: usize) -> Vec<WantedFile> {
    mission["parts"]
        .get(index)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .flat_map(|computer| computer["items"].as_array().into_iter().flatten())
        .filter(|item| item["type"] == 3)
        .map(|item| WantedFile {
            name: item["fileName"].as_str().unwrap_or_default().to_owned(),
            folder: item["path"].as_str().unwrap_or_default().to_owned(),
            random_path: item["randomPath"] == true,
        })
        .collect()
}

pub fn collect_mission_websites(mission: &Value, index: usize) -> Vec<String> {
    mission["parts"]
        .get(index)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .flat_map(|computer| computer["items"].as_array().into_iter().flatten())
        .filter(|item| item["type"] == 3 && item["isWeb"] == true)
        .map(|item| content_file(item["id"].as_str().unwrap_or_default()).to_owned())
        .collect()
}

fn is_untouched_layout_file(file: &ObservedFile) -> bool {
    let mut folder = None;
    let mut parts = file.path.trim_start_matches('/').split('/').peekable();
    let layout = FileSystemLayout::base();

    while let Some(part) = parts.next() {
        if parts.peek().is_some() {
            folder = match folder {
                None => layout.folder(part),
                Some(parent) => parent.folder(part),
            };

            if folder.is_none() {
                return false;
            }
        } else {
            return folder
                .and_then(|folder| folder.file(part))
                .is_some_and(|entry| {
                    file.owner == "root"
                        && file.permissions == entry.permissions
                        && file.binary == entry.binary
                });
        }
    }

    false
}

pub fn find_mission_files(
    files: impl Iterator<Item = ObservedFile>,
    wanted: &[WantedFile],
    websites: &[String],
) -> Vec<(String, String, String)> {
    let mut found_files: Vec<(String, String, String)> = files
        .filter(|file| {
            let name = file.path.rsplit('/').next().unwrap_or_default();

            wanted.iter().any(|item| item.matches(&file.path))
                && !is_untouched_layout_file(file)
                && (name != "website.html" || websites.contains(&file.content))
        })
        .map(|file| {
            (
                file.path.rsplit('/').next().unwrap_or_default().to_owned(),
                file.permissions,
                if file.binary {
                    String::new()
                } else {
                    without_lan_addresses(&file.content)
                },
            )
        })
        .collect();

    found_files.sort();

    found_files
}

pub async fn collect_simulated_files(
    world: &World,
    computer: greyhack_world_core::ComputerId,
) -> Vec<ObservedFile> {
    let mut observed_files = Vec::new();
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
                observed_files.push(ObservedFile {
                    path: child.path.clone(),
                    owner: child.owner.clone(),
                    permissions: child.permissions.to_string(),
                    content: data.content.clone(),
                    binary: data.is_binary(),
                });
            }
        }
    }

    observed_files
}

pub const KINDS: [MissionKind; 7] = [
    MissionKind::Secret,
    MissionKind::Grey,
    MissionKind::Black,
    MissionKind::White,
    MissionKind::ZeroDay,
    MissionKind::Procedural,
    MissionKind::PoliceProcedural,
];

pub const GENERATED_COUNTS: [(MissionKind, u32); 11] = [
    (MissionKind::Secret, 0),
    (MissionKind::Secret, 2),
    (MissionKind::Secret, 4),
    (MissionKind::Secret, 9),
    (MissionKind::Grey, 0),
    (MissionKind::Grey, 2),
    (MissionKind::Black, 0),
    (MissionKind::White, 0),
    (MissionKind::ZeroDay, 0),
    (MissionKind::Procedural, 0),
    (MissionKind::PoliceProcedural, 0),
];

pub fn count_mission_rules(mission: &Value, index: usize) -> usize {
    let mut cumulative_rule_count = 0;
    let mut total = 0;

    for computer in mission["parts"][index].as_array().into_iter().flatten() {
        cumulative_rule_count += computer["items"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|item| item["type"] == 5)
            .count();
        total += cumulative_rule_count;
    }

    if index == 0 && !has_first_part_chain(mission) {
        0
    } else {
        total
    }
}

fn has_first_part_chain(mission: &Value) -> bool {
    matches!(
        mission["missionType"].as_str(),
        Some("HIDDEN" | "PROCEDURAL" | "POLICE_PROCEDURAL")
    )
}

pub fn collect_zero_day_services(mission: &Value, index: usize) -> Vec<ServiceId> {
    mission["parts"][index]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|computer| computer["items"].as_array().into_iter().flatten())
        .filter(|item| item["type"] == 4)
        .filter_map(|item| ServiceId::from_code(item["service"].as_i64()?))
        .collect()
}
