use greyhack_behaviour::{
    FileData, FileKind, Gender, LogAction, LogEntry, ROOT_USER, Word, format_date,
    generate_web_domain, parse_date,
};
use greyhack_world_assets::{GameTextTable, content_file};
use mono_random::Random;

use super::computer::ComputerContent;
use super::context::MissionContext;
use super::mission_file::MissionFile;
use super::mission_mail::MissionMail;
use super::resolver::Resolver;
use crate::config::{Archetype, CompanionFileSpec};
use crate::model::{ComputerMission, FileItem, ItemKind, MissionItem, TagMap};
use crate::tags::{generate_in_range, generate_word};

pub(super) fn resolve_game_text(id: &str) -> String {
    GameTextTable::english()
        .get(id)
        .map_or_else(|| id.to_owned(), str::to_owned)
}

pub(super) fn encode_json(value: &str) -> String {
    serde_json::to_string(value).expect("a string is JSON")
}

pub(super) fn encode_json_object(entries: &[(String, String)]) -> String {
    let body: Vec<String> = entries
        .iter()
        .map(|(key, value)| format!("{}:{}", encode_json(key), encode_json(value)))
        .collect();

    format!("{{{}}}", body.join(","))
}

/// `Router.TryParseTagIndex`.
pub(super) fn parse_tag_index(placeholder: &str, prefix: &str) -> Option<usize> {
    placeholder.strip_prefix(prefix)?.parse().ok()
}

/// `IP.GetSeedFromIP`.
pub fn derive_seed_from_ip(address: &str) -> i32 {
    address
        .parse::<std::net::Ipv4Addr>()
        .map_or(0, |address| i32::from_le_bytes(address.octets()))
}

/// Grey Hack `MissionTextReplacer.ApplyKeyReplacements`: longest keys first.
pub(super) fn apply_replacements(text: &str, tags: &TagMap) -> String {
    let mut keys: Vec<&String> = tags.keys().collect();

    keys.sort_by_key(|key| std::cmp::Reverse(key.len()));

    keys.into_iter().fold(text.to_owned(), |text, key| {
        text.replace(key.as_str(), &tags[key])
    })
}

/// `FileItem.ShuffleRows`.
pub(super) fn shuffle_rows(text: &str, seed: i32) -> String {
    const OPEN: &str = "$SHUFFLE_ROWS\n";
    const CLOSE: &str = "\n$END_SHUFFLE_ROWS";

    if !text.contains("$SHUFFLE_ROWS") {
        return text.to_owned();
    }

    let mut random = Random::new(seed);
    let mut result = String::new();
    let mut tail = text;

    while let Some(start) = tail.find(OPEN) {
        let Some(end) = tail[start + OPEN.len()..].find(CLOSE) else {
            break;
        };
        let body_start = start + OPEN.len();
        let body = &tail[body_start..body_start + end];
        let mut rows: Vec<&str> = body.split('\n').collect();

        for position in (1..rows.len()).rev() {
            let swap_index = random.next_below(position + 1);

            rows.swap(position, swap_index);
        }

        result.push_str(&tail[..start]);
        result.push_str(&rows.join("\n"));
        tail = &tail[body_start + end + CLOSE.len()..];
    }

    result.push_str(tail);

    result
}

pub(super) type PlaceholderList = Vec<(String, String)>;

/// The lines of a conversation text: speaker (0 sends, 1 receives) and text.
pub(super) fn parse_conversation_lines(id: &str) -> Vec<(u8, String)> {
    #[derive(serde::Deserialize)]
    struct Line {
        #[serde(rename = "idNpc")]
        speaker: u8,
        text: String,
    }

    serde_json::from_str::<Vec<Line>>(&resolve_game_text(id)).map_or_else(
        |_| Vec::new(),
        |lines| {
            lines
                .into_iter()
                .map(|line| (line.speaker, line.text))
                .collect()
        },
    )
}

/// `Router.BuildMissionMailAddress`.
pub(super) fn build_mission_mail_address(forced_surname: &str, random: &mut Random) -> String {
    let surname = if forced_surname.is_empty() {
        generate_word(Word::Surname, random)
    } else {
        forced_surname.to_owned()
    };
    let company = generate_word(Word::Corporation, random);

    format!("{surname}@{}", generate_web_domain(&company, random))
}

pub(super) fn format_date_text(seconds: u64) -> String {
    format_date(seconds)
}

struct ItemWriter<'a, 'b> {
    context: &'a MissionContext<'b>,
    random: &'a mut Random,
    content: &'a mut ComputerContent,
    owner: &'a String,
    home: &'a String,
}

impl ItemWriter<'_, '_> {
    fn write_chat_log(&mut self, item: &MissionItem, tags: &TagMap) {
        let ItemKind::ChatLog {
            force_npc_receive,
            index_npc,
            random_path,
            path,
        } = &item.kind
        else {
            unreachable!()
        };
        let resolver = Resolver {
            context: self.context,
        };

        let gender = if self.random.next_double() > 0.5 {
            Gender::Male
        } else {
            Gender::Female
        };
        let recipient_name = if *force_npc_receive {
            self.context
                .npcs
                .get(usize::try_from(*index_npc).unwrap_or(usize::MAX))
                .map(|npc| npc.name.clone())
                .unwrap_or_default()
        } else {
            gender.select_first_name(|length| self.random.next_below(length))
        };
        let body = resolver.to_conversation_json(&item.id, self.owner, &recipient_name, tags);
        let name = format!("chat{}.log", generate_in_range(self.random, 0, 1000));
        let mut data = FileData::from_text(&body);

        data.kind = FileKind::ChatLog;
        data.default_content = true;

        let folder = if *random_path {
            format!("{}{path}", self.home).replace("//", "/")
        } else {
            path.clone()
        };

        self.content.files.push(MissionFile {
            folder,
            name,
            data,
            owner: self.owner.clone(),
            permissions: None,
            symlink: String::new(),
            timestamp: None,
            folder_permissions: None,
            create_folder: false,
        });
    }

    fn write_system_log(&mut self, item: &MissionItem) {
        let ItemKind::SystemLog {
            action,
            port,
            to_computer_idx,
            is_receiving_conn,
        } = &item.kind
        else {
            unreachable!()
        };

        let mut ip = self.context.public_ip.to_owned();
        let mut remote_ip = usize::try_from(*to_computer_idx)
            .ok()
            .and_then(|index| self.context.group.get(index))
            .cloned()
            .unwrap_or_default();

        if *is_receiving_conn {
            std::mem::swap(&mut ip, &mut remote_ip);
        }

        self.content.log_entries.push(LogEntry {
            action: LogAction::from_code(i64::from(*action)).unwrap_or(LogAction::Open),
            ip,
            fecha: format_date_text(self.context.now),
            puerto: i64::from(*port),
            file: "system.log".to_owned(),
            bounce_ip: remote_ip,
            player_net_id: String::new(),
            tutorial: false,
            token_trace: String::new(),
        });
    }

    fn write_mails(&mut self, item: &MissionItem, tags: &TagMap) {
        let ItemKind::Mails {
            force_npc_receive,
            index_npc,
            use_network_npc_sender,
            title_id,
        } = &item.kind
        else {
            unreachable!()
        };
        let resolver = Resolver {
            context: self.context,
        };

        let counterparty_address = if *use_network_npc_sender {
            build_mission_mail_address("", self.random)
        } else {
            let preset = if *force_npc_receive {
                self.context
                    .npcs
                    .get(usize::try_from(*index_npc).unwrap_or(usize::MAX))
                    .map(|npc| npc.surname.clone())
                    .unwrap_or_default()
            } else {
                String::new()
            };

            build_mission_mail_address(&preset, self.random)
        };
        let lines = parse_conversation_lines(&item.id)
            .into_iter()
            .map(|(speaker, line)| {
                let line = apply_replacements(&line, tags);

                (speaker, resolve_mail_text(&resolver, &line, tags))
            })
            .collect();

        self.content.mails.push(MissionMail {
            title: if title_id.is_empty() {
                "RE: stuff".to_owned()
            } else {
                resolve_game_text(title_id)
            },
            counterparty_address,
            is_counterparty_sender: *use_network_npc_sender,
            lines,
        });
    }
}

/// Grey Hack `Router.PostGenMission`.
pub fn build_computer_content(
    context: &MissionContext<'_>,
    computer: &ComputerMission,
) -> Option<ComputerContent> {
    if context.users.is_empty() {
        return None;
    }

    let resolver = Resolver { context };
    let mut random = Random::new(context.seed);
    let owner = select_mission_owner(context, computer, &mut random);
    let owner_password = context
        .users
        .iter()
        .find(|(name, _)| *name == owner)
        .map_or_else(String::new, |(_, password)| password.clone());
    let home = if owner == ROOT_USER {
        "/root".to_owned()
    } else {
        format!("/home/{owner}")
    };
    let mut content = ComputerContent {
        owner: owner.clone(),
        ..ComputerContent::default()
    };
    let objective = computer
        .procedural_archetype
        .map(|archetype| prepare_objective(context, archetype, &owner, &home, &mut content));

    let mut writer = ItemWriter {
        context,
        random: &mut random,
        content: &mut content,
        owner: &owner,
        home: &home,
    };

    for item in &computer.items {
        let mut tags = resolver.resolve_tags(&item.runtime_tags);

        if item.is_evidence
            && let Some(objective) = &objective
        {
            tags.extend(objective.clone());
        }

        match &item.kind {
            ItemKind::ChatLog { .. } => writer.write_chat_log(item, &tags),
            ItemKind::TextFile(file) => {
                write_text_file(
                    &resolver,
                    writer.content,
                    item,
                    file,
                    &tags,
                    &owner,
                    &owner_password,
                    &home,
                );
            }
            ItemKind::SystemLog { .. } => writer.write_system_log(item),
            ItemKind::Mails { .. } => writer.write_mails(item, &tags),
            ItemKind::Service { .. } | ItemKind::Firewall(_) => {}
        }
    }

    Some(content)
}

/// Grey Hack `HelperConversation.ResolveText`.
pub(super) fn resolve_mail_text(resolver: &Resolver<'_>, line: &str, tags: &TagMap) -> String {
    let (public_references, local_references, npc_references) =
        resolver.collect_references(&[apply_replacements(line, tags)]);
    let mut text = apply_replacements(line, tags);

    for (key, value) in public_references
        .into_iter()
        .chain(local_references)
        .chain(npc_references)
    {
        text = text.replace(&key, &value);
    }

    text.replace("$IP_ZERODAY", resolver.context.zero_day_ip)
}

/// Grey Hack `Router.GetMissionOwnerUser`.
pub(super) fn select_mission_owner(
    context: &MissionContext<'_>,
    computer: &ComputerMission,
    random: &mut Random,
) -> String {
    let random_user = if context.users.len() == 1 {
        context.users[0].0.clone()
    } else {
        context.users[1 + random.next_below(context.users.len() - 1)]
            .0
            .clone()
    };

    usize::try_from(computer.clone_npc_pc_idx)
        .ok()
        .and_then(|index| context.npcs.get(index))
        .filter(|npc| !npc.surname.is_empty())
        .and_then(|npc| {
            context
                .users
                .iter()
                .find(|(name, _)| *name == npc.surname)
                .map(|(name, _)| name.clone())
        })
        .unwrap_or(random_user)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn write_text_file(
    resolver: &Resolver<'_>,
    content: &mut ComputerContent,
    item: &MissionItem,
    file: &FileItem,
    tags: &TagMap,
    owner: &str,
    owner_password: &str,
    home: &str,
) {
    if let Some(password) = tags.get("$HISTORICAL_PASSWORD") {
        content.passwords.push(password.clone());
    }

    let apply = |text: &str| apply_replacements(&shuffle_rows(text, file.row_shuffle_seed), tags);
    let name = apply(&file.file_name);
    let body = if file.is_pdf {
        resolver.to_pdf_json(&item.id, tags)
    } else if file.is_web {
        apply(content_file(&item.id))
    } else if file.is_binary {
        apply(&file.raw_content)
    } else {
        resolver.resolve_text(&resolve_game_text(&item.id), Some(file), tags)
    };
    let mut data = if file.is_pdf {
        FileData {
            kind: FileKind::Pdf,
            ..FileData::from_binary_size(FileData::calculate_binary_size(&name, false))
        }
    } else if file.is_script {
        FileData::from_script(&body)
    } else if file.is_image {
        FileData {
            kind: FileKind::Image,
            ..FileData::from_binary_size(FileData::calculate_binary_size(&name, false))
        }
    } else if file.is_binary {
        FileData::from_binary_size(FileData::calculate_binary_size(&name, false))
    } else {
        FileData::default()
    };

    if !file.is_script {
        data.content.clone_from(&body);

        if !data.is_binary() {
            data.size = body.encode_utf16().count() as u64;
        }
    }

    data.default_content = true;
    data.allow_import = file.allow_import;

    if file.encrypt_with_owner_password {
        owner_password.clone_into(&mut data.encrypt_password);
    } else if !file.encryption_password.is_empty() {
        data.encrypt_password = apply(&file.encryption_password);
    }

    let timestamp = tags
        .get("$FILE_TIMELINE_TIMESTAMP")
        .map(|value| parse_date(&value.replacen(' ', " - ", 1)));
    let folder = if file.random_path {
        format!("{home}{}", file.path).replace("//", "/")
    } else {
        file.path.clone()
    };
    let symlink = if file.symlink_target.is_empty() {
        String::new()
    } else {
        resolver.resolve_text(&file.symlink_target, Some(file), tags)
    };
    let file_owner = if file.owner.is_empty() {
        owner.to_owned()
    } else {
        file.owner.clone()
    };

    content.files.push(MissionFile {
        folder: folder.clone(),
        name,
        data,
        owner: file_owner,
        permissions: (!file.permissions.is_empty()).then(|| file.permissions.clone()),
        symlink,
        timestamp,
        folder_permissions: (!file.directory_permissions.is_empty())
            .then(|| file.directory_permissions.clone()),
        create_folder: !file.directory_permissions.is_empty(),
    });

    for companion in &file.companion_files {
        content.files.push(build_companion_file(
            resolver, file, companion, &folder, owner, tags,
        ));
    }
}

pub(super) fn build_companion_file(
    resolver: &Resolver<'_>,
    file: &FileItem,
    companion: &CompanionFileSpec,
    folder: &str,
    owner: &str,
    tags: &TagMap,
) -> MissionFile {
    let body = if companion.text_id.is_empty() {
        companion.content.clone()
    } else {
        resolver.resolve_text(&resolve_game_text(&companion.text_id), Some(file), tags)
    };
    let mut data = FileData::from_text(&body);

    data.default_content = true;

    if !companion.encryption_password.is_empty() {
        data.encrypt_password = apply_replacements(
            &shuffle_rows(&companion.encryption_password, file.row_shuffle_seed),
            tags,
        );
    }

    MissionFile {
        folder: folder.to_owned(),
        name: companion.file_name.clone(),
        data,
        owner: owner.to_owned(),
        permissions: (!companion.permissions.is_empty()).then(|| companion.permissions.clone()),
        symlink: String::new(),
        timestamp: None,
        folder_permissions: None,
        create_folder: false,
    }
}

/// Grey Hack `Router.PrepareProceduralObjective`.
pub(super) fn prepare_objective(
    context: &MissionContext<'_>,
    archetype: Archetype,
    owner: &str,
    home: &str,
    content: &mut ComputerContent,
) -> TagMap {
    let mut random = Random::new(context.objective_seed);
    let mut tags = TagMap::new();
    let mut target_user = owner.to_owned();
    let add = |content: &mut ComputerContent,
               path: &str,
               body: &str,
               file_owner: &str,
               key: Option<&str>| {
        let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
        let mut data = FileData::from_text(body);

        data.default_content = true;

        if let Some(key) = key {
            key.clone_into(&mut data.encrypt_password);
        }

        content.files.push(MissionFile {
            folder: if folder.is_empty() {
                "/".to_owned()
            } else {
                folder.to_owned()
            },
            name: name.to_owned(),
            data,
            owner: file_owner.to_owned(),
            permissions: Some("-rw-------".to_owned()),
            symlink: String::new(),
            timestamp: None,
            folder_permissions: None,
            create_folder: true,
        });
    };

    match archetype {
        Archetype::Fraud => ROOT_USER.clone_into(&mut target_user),
        Archetype::CorporateEspionage => add(
            content,
            &format!("{home}/tender_dossier.txt"),
            &resolve_game_text("PROCM_OBJECTIVE_DOSSIER"),
            owner,
            None,
        ),
        Archetype::Ransomware => {
            let key = format!(
                "restore{}",
                generate_in_range(&mut random, 10_000_000, 99_999_999)
            );

            add(
                content,
                &format!("{home}/client_backup.enc"),
                &resolve_game_text("PROCM_OBJECTIVE_BACKUP"),
                owner,
                Some(&key),
            );
            add(content, "/root/recovery_key.txt", &key, ROOT_USER, None);
        }
        Archetype::Extortion => add(
            content,
            &format!("{home}/publication_package.txt"),
            &resolve_game_text("PROCM_OBJECTIVE_PUBLICATION"),
            owner,
            None,
        ),
        Archetype::EvidenceFabrication => {
            let original_session = format!("{:08X}", random.next_int());
            let mut fabricated_session;

            loop {
                fabricated_session = format!("{:08X}", random.next_int());

                if fabricated_session != original_session {
                    break;
                }
            }

            tags.insert("$ORIGINAL_SESSION".to_owned(), original_session);
            tags.insert("$FABRICATED_SESSION".to_owned(), fabricated_session.clone());
            add(
                content,
                &format!("{home}/incident_report.txt"),
                &resolve_game_text("PROCM_OBJECTIVE_INCIDENT")
                    .replace("$FABRICATED_SESSION", &fabricated_session),
                owner,
                None,
            );
        }
        Archetype::Sabotage | Archetype::IdentityTheft | Archetype::AccessSales => {}
    }

    tags.insert("$TARGET_USER".to_owned(), target_user);

    tags
}

/// Grey Hack `NetworkLan.ConfigureRouterLogs`.
pub fn build_router_log(
    group: &[String],
    mission_computers: &[(String, &ComputerMission)],
    now: u64,
) -> Vec<LogEntry> {
    let mut entries = Vec::new();

    for (local_ip, computer) in mission_computers {
        for item in &computer.items {
            if let ItemKind::SystemLog {
                action,
                port,
                to_computer_idx,
                ..
            } = &item.kind
                && *action == LogAction::Bounce as u8
            {
                entries.push(LogEntry {
                    action: LogAction::Bounce,
                    ip: local_ip.clone(),
                    fecha: format_date_text(now),
                    puerto: i64::from(*port),
                    file: "system.log".to_owned(),
                    bounce_ip: usize::try_from(*to_computer_idx)
                        .ok()
                        .and_then(|index| group.get(index))
                        .cloned()
                        .unwrap_or_default(),
                    player_net_id: String::new(),
                    tutorial: false,
                    token_trace: String::new(),
                });
            }
        }
    }

    entries
}
