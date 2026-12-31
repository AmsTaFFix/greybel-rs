use greyhack_behaviour::hash_password;

use super::attachments::{create_pending_service, resolve_remote_target_beat};
use super::beat::Beat;
use super::build::{MAX_NETWORK_INDEX, TagStore};
use super::build_error::BuildError;
use super::npcs::{create_npc, ensure_npc_for_beat, ensure_npc_password};
use super::pending_system_log::PendingSystemLog;
use super::state::BuildState;
use crate::config::{EvidenceType, TemplateOption};
use crate::model::TagMap;
use crate::tags;
use crate::tags::{generate_alphanumeric, generate_in_range};

/// Grey Hack `ProcMissionBuilder.ResolveRuntimeTags`.
#[allow(clippy::too_many_lines)]
pub(super) fn resolve_runtime_tags(
    state: &mut BuildState<'_>,
    current: &Beat<'_>,
    next: Option<&Beat<'_>>,
    option: &TemplateOption,
    shared_tag_store: &mut Option<TagStore>,
) -> Result<TagMap, BuildError> {
    let mut tags = TagMap::new();
    let has_next_local = option.contains_evidence(EvidenceType::NextNodeLocal);
    let has_next_remote = option.contains_evidence(EvidenceType::NextNodeRemote);
    let local_next_beat = if has_next_local {
        next.filter(|next| next.network == current.network)
    } else {
        None
    };

    if has_next_local {
        let target = local_next_beat.ok_or(BuildError::MissingBeat)?;

        tags.insert(
            "$IP_LOCAL".to_owned(),
            format_local_placeholder(target.local),
        );
    }

    if has_next_remote {
        let mut network = next.map_or(current.network, |next| next.network);

        if network <= current.network {
            network = (current.network + 1).min(MAX_NETWORK_INDEX);
        }

        tags.insert("$IP_REMOTE".to_owned(), format_public_placeholder(network));
        tags.insert(
            "$IP_REMLOCAL".to_owned(),
            format_local_placeholder(next.map_or(current.local, |next| next.local)),
        );
    }

    let (mut public_ip_count, mut local_ip_count, mut random_string_count, mut random_npc_count) =
        (0, 0, 0, 0);

    for function in &option.evidence {
        match function.kind {
            EvidenceType::NpcNameGlobal => {
                if state.global_npc_index < 0 {
                    state.global_npc_index = create_npc(state);
                }

                tags.insert(
                    "$NPC_NAME_GLOBAL".to_owned(),
                    format_npc_placeholder(state.global_npc_index),
                );

                if function.force_account_on_current_node {
                    state
                        .npc_by_beat
                        .insert(current.index, state.global_npc_index);
                }

                if function.force_account_on_next_node
                    && let Some(next) = next
                {
                    state.npc_by_beat.insert(next.index, state.global_npc_index);
                }
            }
            EvidenceType::NpcNameLocal => {
                let target = local_next_beat.ok_or(BuildError::MissingBeat)?;
                let npc = ensure_npc_for_beat(state, target.index);

                tags.insert("$NPC_NAME_LOCAL".to_owned(), format_npc_placeholder(npc));
            }
            EvidenceType::NextNpcPassword | EvidenceType::NextNpcEncryptedPassword => {
                let beat = resolve_remote_target_beat(current, next);
                let npc = ensure_npc_for_beat(state, beat);
                let password = ensure_npc_password(state, npc);

                if function.kind == EvidenceType::NextNpcEncryptedPassword {
                    tags.insert(
                        "$NEXT_NPC_ENCRYPTED_PASSWORD".to_owned(),
                        hash_password(&password),
                    );
                } else {
                    tags.insert("$NEXT_NPC_PASSWORD".to_owned(), password);
                }
            }
            EvidenceType::NextServiceLocal => {
                let target = local_next_beat.ok_or(BuildError::MissingBeat)?;

                state
                    .pending_services
                    .push(create_pending_service(target.index, function));
            }
            EvidenceType::NextServiceRemote => {
                state.pending_services.push(create_pending_service(
                    resolve_remote_target_beat(current, next),
                    function,
                ));
            }
            EvidenceType::NextSystemLog => {
                let mut to_computer = current.network;

                if let Some(next) = next
                    && next.option.text_id.is_empty()
                    && next.network == to_computer
                    && to_computer > 0
                {
                    to_computer -= 1;
                }

                state.pending_system_logs.push(PendingSystemLog {
                    beat: resolve_remote_target_beat(current, next),
                    to_computer,
                    spec: function.system_log_spec.clone(),
                });
            }
            EvidenceType::ActualSystemLog => {
                state.pending_system_logs.push(PendingSystemLog {
                    beat: current.index,
                    to_computer: next.map_or(current.network, |next| next.network),
                    spec: function.system_log_spec.clone(),
                });
            }
            EvidenceType::RandomPublicIp => {
                public_ip_count += 1;
                tags.insert(
                    format_indexed_tag("$RANDOM_PUBLIC_IP", public_ip_count),
                    tags::generate_public_ip(state.random),
                );
            }
            EvidenceType::RandomLocalIp => {
                local_ip_count += 1;
                tags.insert(
                    format_indexed_tag("$RANDOM_LOCAL_IP", local_ip_count),
                    tags::generate_local_ip(state.random),
                );
            }
            EvidenceType::RandomStringLocal => {
                random_string_count += 1;
                tags.insert(
                    format_indexed_tag("$RANDOM_STRING_LOCAL", random_string_count),
                    generate_alphanumeric(state.random, 8),
                );
            }
            EvidenceType::HistoricalPassword => {
                tags.insert(
                    "$HISTORICAL_PASSWORD".to_owned(),
                    generate_alphanumeric(state.random, 8),
                );
            }
            EvidenceType::RandomStringGlobal => {
                if state.global_random_string.is_none() {
                    state.global_random_string = Some(generate_alphanumeric(state.random, 8));
                }

                tags.insert(
                    "$RANDOM_STRING_GLOBAL".to_owned(),
                    state.global_random_string.clone().unwrap_or_default(),
                );
            }
            EvidenceType::NpcNameRandom => {
                random_npc_count += 1;

                let npc = create_npc(state);

                tags.insert(
                    format_indexed_tag("$NPC_NAME_RANDOM", random_npc_count),
                    format_npc_placeholder(npc),
                );
            }
            EvidenceType::TransferBalance => {
                tags::add_transfer_balance_tags(&mut tags, state.random)
            }
            EvidenceType::SplitPayment => tags::add_split_payment_tags(&mut tags, state.random),
            EvidenceType::BlockCoverage => tags::add_block_coverage_tags(&mut tags, state.random),
            EvidenceType::DigitChecksum => tags::add_digit_checksum_tags(&mut tags, state.random),
            EvidenceType::FileTimeline => tags::add_file_timeline_tags(&mut tags, state.random),
            EvidenceType::CircularLog => {
                tags.insert(
                    "$CIRCULAR_LOG_NEXT".to_owned(),
                    generate_in_range(state.random, 0, 5).to_string(),
                );
            }
            EvidenceType::RevisionBoundary => {
                tags::add_revision_boundary_tags(&mut tags, state.random)
            }
            EvidenceType::ClockOffset | EvidenceType::OctetPermutation => {
                let tag_store = shared_tag_store.get_or_insert_with(TagStore::default);
                let current = tag_store.borrow().get(&function.kind).cloned();
                let values = match current {
                    Some(values) => values,
                    None => {
                        let values = if function.kind == EvidenceType::ClockOffset {
                            tags::generate_clock_offset_tags(state.random)
                        } else {
                            tags::generate_octet_permutation_tags(state.random)
                        };

                        tag_store.borrow_mut().insert(function.kind, values.clone());

                        values
                    }
                };

                tags.extend(values);
            }
            EvidenceType::NextNodeLocal | EvidenceType::NextNodeRemote => {}
        }
    }

    Ok(tags)
}

pub(super) fn format_indexed_tag(base: &str, occurrence: i32) -> String {
    if occurrence <= 1 {
        base.to_owned()
    } else {
        format!("{base}{occurrence}")
    }
}

pub(super) fn format_public_placeholder(network: i32) -> String {
    format!("$IP_IDX{}", network.max(0))
}

pub(super) fn format_local_placeholder(local: i32) -> String {
    format!("$IP_LOCAL_IDX{}", local.max(0))
}

pub(super) fn format_npc_placeholder(npc: i32) -> String {
    format!("$NPC_IDX{}", npc.max(0))
}
