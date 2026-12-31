use mono_random::Random;

use super::context::MissionContext;
use super::functions::{
    PlaceholderList, apply_replacements, derive_seed_from_ip, encode_json, encode_json_object,
    parse_conversation_lines, parse_tag_index, resolve_game_text, shuffle_rows,
};
use crate::model::{FileItem, TagMap};

pub(super) struct Resolver<'a> {
    pub(super) context: &'a MissionContext<'a>,
}

impl Resolver<'_> {
    /// `Router.ResolveMissionRuntimeTags`.
    pub(super) fn resolve_tags(&self, tags: &TagMap) -> TagMap {
        if tags.is_empty() {
            return TagMap::new();
        }

        let mut tags = tags.clone();

        if let Some(remote) = tags.get("$IP_REMOTE").cloned()
            && let Some(network) = parse_tag_index(&remote, "$IP_IDX")
            && let Some(placeholder) = tags.get("$IP_REMLOCAL").cloned()
            && let Some(local) = parse_tag_index(&placeholder, "$IP_LOCAL_IDX")
        {
            let remote_local_ip = self.resolve_network_local_ip(network, local);

            tags.insert(
                "$IP_REMLOCAL".to_owned(),
                remote_local_ip.unwrap_or_else(|| "unknown".to_owned()),
            );
        }

        self.resolve_decoys(&mut tags);

        tags
    }

    /// `Router.TryResolveNetworkLocalIp`.
    pub(super) fn resolve_network_local_ip(&self, network: usize, local: usize) -> Option<String> {
        let address = self.context.group.get(network)?;
        let local_ips = if address == self.context.public_ip {
            self.context.local_ips.to_vec()
        } else {
            (self.context.remote_local_ips)(network)
        };

        local_ips.get(local).cloned()
    }

    /// `MissionTextReplacer.ResolveDecoyIpCollisions`.
    pub(super) fn resolve_decoys(&self, tags: &mut TagMap) {
        let keys: Vec<String> = tags
            .keys()
            .filter(|key| {
                key.starts_with("$RANDOM_LOCAL_IP") || key.starts_with("$RANDOM_PUBLIC_IP")
            })
            .cloned()
            .collect();

        if keys.is_empty() {
            return;
        }

        let resolve_address = |value: &str| {
            if let Some(index) = parse_tag_index(value, "$IP_IDX") {
                self.context.group.get(index).cloned().unwrap_or_default()
            } else if let Some(index) = parse_tag_index(value, "$IP_LOCAL_IDX") {
                self.context
                    .local_ips
                    .get(index)
                    .cloned()
                    .unwrap_or_default()
            } else {
                value.to_owned()
            }
        };
        let mut unavailable = std::collections::HashSet::new();

        for key in ["$IP_LOCAL", "$IP_REMOTE", "$IP_REMLOCAL"] {
            if let Some(value) = tags.get(key) {
                unavailable.insert(resolve_address(value));
            }
        }

        // The keys are visited in ordinal order (`BTreeMap` order is byte order).
        for key in keys {
            let is_local = key.starts_with("$RANDOM_LOCAL_IP");
            let mut value = tags[&key].clone();

            if !unavailable.insert(value.clone()) {
                let mut random = Random::new(derive_seed_from_ip(&value));

                loop {
                    value = if is_local {
                        crate::tags::generate_local_ip(&mut random)
                    } else {
                        crate::tags::generate_public_ip(&mut random)
                    };

                    if unavailable.insert(value.clone()) {
                        break;
                    }
                }

                tags.insert(key, value);
            }
        }
    }

    /// Grey Hack `FileItem.ResolveText`.
    pub(super) fn resolve_text(
        &self,
        text: &str,
        file: Option<&FileItem>,
        tags: &TagMap,
    ) -> String {
        let mut text = match file {
            Some(file) => apply_replacements(&shuffle_rows(text, file.row_shuffle_seed), tags),
            None => apply_replacements(text, tags),
        };

        for (index, address) in self.context.group.iter().enumerate() {
            text = text.replace(&format!("$IP_IDX{index}"), address);
        }

        for (index, address) in self.context.local_ips.iter().enumerate() {
            text = text.replace(&format!("$IP_LOCAL_IDX{index}"), address);
        }

        if text.contains("$PASS_IDX") || text.contains("$NPC_IDX") {
            for (index, npc) in self.context.npcs.iter().enumerate() {
                text = text
                    .replace(
                        &format!("$PASS_IDX{index}"),
                        npc.forced_pass.as_deref().unwrap_or(""),
                    )
                    .replace(&format!("$NPC_IDX{index}"), &npc.surname);
            }
        }

        text
    }

    /// Grey Hack `HelperConversation`/`HelperPDF`, in the order the game finds them.
    pub(super) fn collect_references(
        &self,
        lines: &[String],
    ) -> (PlaceholderList, PlaceholderList, PlaceholderList) {
        let mut public_references = Vec::new();
        let mut local_references = Vec::new();
        let mut npc_references = Vec::new();

        for line in lines {
            for (tag, addresses, references) in [
                ("$IP_IDX", self.context.group, &mut public_references),
                (
                    "$IP_LOCAL_IDX",
                    self.context.local_ips,
                    &mut local_references,
                ),
            ] {
                if let Some(tag_start) = line.find(tag)
                    && let Some(key) = line.get(tag_start..tag_start + tag.len() + 1)
                    && let Some(digit) = key.chars().last().and_then(|c| c.to_digit(10))
                    && !references.iter().any(|(current, _)| current == key)
                    && let Some(address) = addresses.get(digit as usize)
                {
                    references.push((key.to_owned(), address.clone()));
                }
            }

            let mut tail = line.as_str();

            for _ in 0..self.context.npcs.len() {
                let Some(tag_start) = tail.find("$NPC_IDX") else {
                    continue;
                };
                let Some(key) = tail.get(tag_start..tag_start + "$NPC_IDX".len() + 1) else {
                    break;
                };

                if let Some(digit) = key.chars().last().and_then(|c| c.to_digit(10))
                    && !npc_references.iter().any(|(current, _)| current == key)
                    && let Some(npc) = self.context.npcs.get(digit as usize)
                {
                    npc_references.push((key.to_owned(), npc.complete_name()));
                }

                tail = &tail[tag_start + "$NPC_IDX".len() + 1..];
            }
        }

        (public_references, local_references, npc_references)
    }

    /// Grey Hack `HelperConversation.ToJson`.
    pub(super) fn to_conversation_json(
        &self,
        id: &str,
        sender_name: &str,
        recipient_name: &str,
        tags: &TagMap,
    ) -> String {
        let lines = parse_conversation_lines(id);
        let lines: Vec<String> = lines
            .iter()
            .map(|(_, line)| apply_replacements(line, tags))
            .collect();
        let (public_references, local_references, npc_references) = self.collect_references(&lines);
        let tag_list: Vec<(String, String)> = tags.clone().into_iter().collect();
        // `HelperConversation.ConfigZeroDayIP`.
        let zero_day_ip = if lines.iter().any(|line| line.contains("$IP_ZERODAY")) {
            self.context.zero_day_ip
        } else {
            ""
        };

        format!(
            r#"{{"chatID":{},"users":{{"SEND":{},"RECEIVE":{}}},"idxPublicIPs":{},"idxLocalIPs":{},"idxNpcs":{},"runtimeTags":{},"zeroDayNetworkIP":{}}}"#,
            encode_json(id),
            encode_json(sender_name),
            encode_json(recipient_name),
            encode_json_object(&public_references),
            encode_json_object(&local_references),
            encode_json_object(&npc_references),
            encode_json_object(&tag_list),
            encode_json(zero_day_ip),
        )
    }

    /// Grey Hack `HelperPDF.ToJson`.
    pub(super) fn to_pdf_json(&self, id: &str, tags: &TagMap) -> String {
        let lines: Vec<String> = resolve_game_text(id)
            .split('\n')
            .map(|line| apply_replacements(line, tags))
            .collect();
        let (public_references, local_references, npc_references) = self.collect_references(&lines);
        let tag_list: Vec<(String, String)> = tags.clone().into_iter().collect();

        format!(
            r#"{{"textID":{},"imgID":"","idxPublicIPs":{},"idxLocalIPs":{},"idxNpcs":{},"runtimeTags":{}}}"#,
            encode_json(id),
            encode_json_object(&public_references),
            encode_json_object(&local_references),
            encode_json_object(&npc_references),
            encode_json_object(&tag_list),
        )
    }
}
