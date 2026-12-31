use greyhack_behaviour::{
    FileKind, PermissionSet, ROOT_USER, SYSTEM_LOG_FOLDER, SYSTEM_LOG_NAME, SYSTEM_LOG_PATH,
    SystemLog,
};
use greyhack_world_core::NodeId;
use greyhack_world_libraries::{ComputerDraft, FileSystemDraft, NodeDraft};
use greyhack_world_missions::{Assignment, ComputerContent, MissionFile, PreGenNpc};

pub(super) fn default_folder_permissions() -> PermissionSet {
    PermissionSet::from_folder_flag(true)
}

pub(super) fn build_system_log_data(log: &SystemLog) -> greyhack_behaviour::FileData {
    let mut data = greyhack_behaviour::FileData::from_text(&log.to_json());

    data.kind = FileKind::SystemLog;
    data.default_content = true;

    data
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "NetworkLan.GetMissionNpcReplacementIndex truncates its scaled random draw like C# (int)"
)]
pub(super) fn replaced_account(
    draft: &ComputerDraft,
    npc: &PreGenNpc,
    assignment: &Assignment,
) -> Option<String> {
    if draft.users.iter().any(|user| user.name == npc.surname) {
        return Some(npc.surname.clone());
    }

    let other_users: Vec<&str> = draft
        .users
        .iter()
        .filter(|user| user.name != ROOT_USER)
        .map(|user| user.name.as_str())
        .collect();

    if other_users.is_empty() {
        return None;
    }

    let replacement_index = assignment
        .replacement_draw
        .map_or(0, |draw| (draw * other_users.len() as f64) as usize)
        .min(other_users.len() - 1);

    Some(other_users[replacement_index].to_owned())
}

pub(super) fn rename_account(
    draft: &mut ComputerDraft,
    old_name: &str,
    new_name: &str,
    password: Option<&str>,
) {
    if old_name != new_name
        && let Some(user) = draft.users.iter_mut().find(|user| user.name == old_name)
    {
        new_name.clone_into(&mut user.name);
        user.groups = user
            .groups
            .iter()
            .map(|group| {
                if group == old_name {
                    new_name.to_owned()
                } else {
                    group.clone()
                }
            })
            .collect();

        if let Some(home) = draft
            .filesystem
            .find_folder(&format!("/home/{old_name}"), false)
        {
            new_name.clone_into(&mut draft.filesystem.node_mut(home).name);
        }

        draft.filesystem.rename_owner(old_name, new_name);

        for active in &mut draft.active_users {
            if active == old_name {
                new_name.clone_into(active);
            }
        }
    }

    if let Some(password) = password
        && let Some(user) = draft.users.iter_mut().find(|user| user.name == new_name)
    {
        *user = greyhack_world_core::User {
            name: user.name.clone(),
            groups: user.groups.clone(),
            deletable: user.deletable,
            person: user.person,
            ..greyhack_world_core::User::new(new_name, password)
        };
    }

    draft.write_passwd(true);
}

pub(super) fn add_content(fs: &mut FileSystemDraft, content: &ComputerContent) {
    if !content.log_entries.is_empty() {
        let log = SystemLog {
            content_log: content.log_entries.clone(),
        };
        let open_var = fs
            .find_folder(SYSTEM_LOG_FOLDER, false)
            .is_some_and(|folder_id| fs.node(folder_id).permissions.to_string() == "drwxrwxrwx");
        let owner = ROOT_USER.to_owned();
        let mut file = MissionFile {
            folder: SYSTEM_LOG_FOLDER.to_owned(),
            name: SYSTEM_LOG_NAME.to_owned(),
            data: build_system_log_data(&log),
            owner,
            permissions: open_var.then(|| "-rwxrwxrwx".to_owned()),
            symlink: String::new(),
            timestamp: None,
            folder_permissions: None,
            create_folder: false,
        };

        if fs.find_folder(SYSTEM_LOG_FOLDER, false).is_none() {
            file.create_folder = true;
        }

        put_file(fs, &content.owner, &file);
    }

    debug_assert!(SYSTEM_LOG_PATH.starts_with(SYSTEM_LOG_FOLDER));

    for file in &content.files {
        put_file(fs, &content.owner, file);
    }
}

pub(super) fn put_file(fs: &mut FileSystemDraft, creator: &str, file: &MissionFile) {
    let folder = if file.create_folder {
        Some(ensure_folder(fs, &file.folder, creator))
    } else {
        fs.find_folder(&file.folder, false)
    };
    let Some(folder) = folder else {
        return;
    };

    if let Some(permissions) = file
        .folder_permissions
        .as_deref()
        .and_then(PermissionSet::parse)
    {
        fs.node_mut(folder).permissions = permissions;
    }

    let node = build_mission_node(file);

    fs.add(folder, node);
}

pub(super) fn build_mission_node(file: &MissionFile) -> NodeDraft {
    let mut node = NodeDraft::new_file(
        &file.name,
        &file.owner,
        PermissionSet::from_folder_flag(false),
        file.data.clone(),
    );

    if let Some(permissions) = file.permissions.as_deref().and_then(PermissionSet::parse) {
        node.permissions = permissions;
    }

    if !file.symlink.is_empty() {
        node.symlink.clone_from(&file.symlink);
    }

    if let Some(timestamp) = file.timestamp {
        node.timestamp = timestamp;
    }

    node
}

pub(super) fn ensure_folder(fs: &mut FileSystemDraft, path: &str, owner: &str) -> NodeId {
    let mut current = fs.root();
    let mut full_path = String::new();

    for segment in path.split('/').filter(|segment| !segment.is_empty()) {
        full_path.push('/');
        full_path.push_str(segment);
        current = match fs.find_folder(&full_path, false) {
            Some(folder) => folder,
            None => fs.add(
                current,
                NodeDraft::new_folder(segment, owner, default_folder_permissions()),
            ),
        };
    }

    current
}

#[cfg(test)]
#[path = "tests/mission_drafts.rs"]
pub(crate) mod tests;
