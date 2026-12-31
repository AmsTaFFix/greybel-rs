use std::collections::BTreeMap;

use greyhack_behaviour::{FileData, FileKind, PermissionSet};
use greyhack_world_assets::WorldItemTable;

pub struct Entry {
    pub path: String,
    pub folder: bool,
    pub owner: String,
    pub group: String,
    pub permissions: String,
    pub kind: FileKind,
    pub content: String,
    pub size: u64,
}

pub struct Computer {
    pub standard: bool,
    pub users: Vec<String>,
    pub entries: Vec<Entry>,
}

pub fn count_random_files(computers: &[Computer]) -> usize {
    computers
        .iter()
        .map(|computer| {
            group_home_files(computer)
                .values()
                .map(Vec::len)
                .sum::<usize>()
        })
        .sum()
}

fn is_random_content(entry: &Entry) -> bool {
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&entry.content) else {
        return true;
    };
    let items = WorldItemTable::load();
    let id = match entry.kind {
        FileKind::ChatLog => json["chatID"].as_str(),
        FileKind::Pdf => json["textID"].as_str(),
        _ => return true,
    };

    id.is_none_or(|id| {
        items
            .texts
            .iter()
            .chain(&items.neurobox_texts)
            .any(|item| item.id == id)
    })
}

fn group_home_files(computer: &Computer) -> BTreeMap<&str, Vec<&Entry>> {
    let mut homes: BTreeMap<&str, Vec<&Entry>> = BTreeMap::new();

    for user in &computer.users {
        let prefix = format!("/home/{user}/");

        for entry in &computer.entries {
            if !entry.folder
                && is_random_content(entry)
                && matches!(
                    entry.kind,
                    FileKind::ChatLog | FileKind::Image | FileKind::Pdf
                )
                && entry
                    .path
                    .strip_prefix(&prefix)
                    .is_some_and(|name| !name.contains('/'))
            {
                homes.entry(user).or_default().push(entry);
            }
        }
    }

    homes
}

pub fn find_violations(computers: &[Computer]) -> Vec<String> {
    let items = WorldItemTable::load();
    let texts: Vec<&str> = items
        .texts
        .iter()
        .chain(&items.neurobox_texts)
        .map(|item| item.id.as_str())
        .collect();
    let mut violations = Vec::new();

    for (index, computer) in computers.iter().enumerate() {
        let homes = group_home_files(computer);

        if !computer.standard && !homes.is_empty() {
            violations.push(format!("computer {index}: a device holds random files"));
        }

        if homes.len() > 1 {
            violations.push(format!("computer {index}: random files of several users"));
        }

        for (user, files) in homes {
            let image_count = files
                .iter()
                .filter(|file| file.kind == FileKind::Image)
                .count();
            let non_image_count = files.len() - image_count;
            let mut names: Vec<&str> = files
                .iter()
                .map(|file| file.path.rsplit('/').next().unwrap_or_default())
                .collect();

            names.sort_unstable();
            names.dedup();

            if image_count > 2 || non_image_count > 2 {
                violations.push(format!(
                    "{user}: {non_image_count} files and {image_count} images"
                ));
            }

            if names.len() != files.len() {
                violations.push(format!("{user}: two files of a name"));
            }

            for file in files {
                let name = file.path.rsplit('/').next().unwrap_or_default();

                if file.owner != user || file.group != user {
                    violations.push(format!(
                        "{}: owned by {}:{}",
                        file.path, file.owner, file.group
                    ));
                }

                if file.permissions != PermissionSet::from_folder_flag(false).as_str() {
                    violations.push(format!("{}: permissions {}", file.path, file.permissions));
                }

                if file.size != FileData::calculate_binary_size(name, false) {
                    violations.push(format!("{}: size {}", file.path, file.size));
                }

                match file.kind {
                    FileKind::ChatLog => check_chat_log(file, name, user, &texts, &mut violations),
                    FileKind::Pdf => check_document(file, name, &mut violations),
                    _ => {
                        if !file.content.is_empty()
                            || !items.images.iter().any(|image| image.name == name)
                        {
                            violations.push(format!("{}: not an image of the game", file.path));
                        }
                    }
                }
            }
        }
    }

    violations
}

fn check_chat_log(file: &Entry, name: &str, user: &str, texts: &[&str], found: &mut Vec<String>) {
    let digits = name
        .strip_prefix("chat")
        .and_then(|name| name.strip_suffix(".log"))
        .unwrap_or_default();

    if digits.is_empty() || digits.len() > 3 || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        found.push(format!("{}: not a numbered chat log", file.path));
    }

    let Ok(json) = serde_json::from_str::<serde_json::Value>(&file.content) else {
        found.push(format!("{}: not JSON", file.path));

        return;
    };
    let id = json["chatID"].as_str().unwrap_or_default();
    let receiver = json["users"]["RECEIVE"].as_str().unwrap_or_default();
    let rebuilt_content = format!(
        r#"{{"chatID":{},"users":{{"SEND":{},"RECEIVE":{}}},"idxPublicIPs":{{}},"idxLocalIPs":{{}},"idxNpcs":{{}},"runtimeTags":{{}},"zeroDayNetworkIP":""}}"#,
        serde_json::to_string(id).unwrap_or_default(),
        serde_json::to_string(user).unwrap_or_default(),
        serde_json::to_string(receiver).unwrap_or_default(),
    );

    if rebuilt_content != file.content {
        found.push(format!(
            "{}: content differs from {rebuilt_content}",
            file.path
        ));
    }

    if !texts.contains(&id) || !id.contains("CONV") || id.contains("CASUAL_M") {
        found.push(format!("{}: conversation {id}", file.path));
    }

    if !receiver.chars().next().is_some_and(char::is_uppercase) {
        found.push(format!("{}: name {receiver}", file.path));
    }
}

fn check_document(file: &Entry, name: &str, found: &mut Vec<String>) {
    let items = WorldItemTable::load();
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&file.content) else {
        found.push(format!("{}: not JSON", file.path));

        return;
    };
    let id = json["textID"].as_str().unwrap_or_default();
    let rebuilt_content = format!(
        r#"{{"textID":{},"imgID":"","idxPublicIPs":{{}},"idxLocalIPs":{{}},"idxNpcs":{{}},"runtimeTags":{{}}}}"#,
        serde_json::to_string(id).unwrap_or_default(),
    );

    if rebuilt_content != file.content {
        found.push(format!(
            "{}: content differs from {rebuilt_content}",
            file.path
        ));
    }

    if !items
        .texts
        .iter()
        .chain(&items.neurobox_texts)
        .any(|item| item.id == id && item.name == name && id.contains("FILE"))
    {
        found.push(format!("{}: document {id} is not named {name}", file.path));
    }
}
