use std::collections::HashMap;

use super::beat::Beat;
use super::pending_service::PendingService;
use super::state::BuildState;
use crate::config::EvidenceFunction;
use crate::model::{ItemKind, MissionItem};

pub(super) fn create_pending_service(beat: i32, function: &EvidenceFunction) -> PendingService {
    PendingService {
        beat,
        service: function.service,
        website: function.http_website_text_id.clone(),
    }
}

/// `ProcMissionBuilder.ResolveRemoteTargetBeat`.
pub(super) fn resolve_remote_target_beat(current: &Beat<'_>, next: Option<&Beat<'_>>) -> i32 {
    next.map_or(current.index, |next| next.index)
}

/// `ProcMissionBuilder.ApplyPendingServices`.
pub(super) fn apply_pending_services(
    state: &mut BuildState<'_>,
    computer_by_beat: &HashMap<i32, usize>,
) {
    for pending_service in std::mem::take(&mut state.pending_services) {
        let Some(&computer) = computer_by_beat.get(&pending_service.beat) else {
            continue;
        };
        let items = &mut state.mission.computers[computer].items;
        let has_service = items.iter().any(|item| {
            matches!(&item.kind, ItemKind::Service { service, .. } if *service == pending_service.service)
        });

        if !has_service {
            items.push(MissionItem::new(
                &pending_service.website,
                ItemKind::Service {
                    service: pending_service.service,
                    allow_duplicates: false,
                },
            ));
        }
    }
}

/// `ProcMissionBuilder.ApplyPendingSystemLogs`.
pub(super) fn apply_pending_system_logs(
    state: &mut BuildState<'_>,
    computer_by_beat: &HashMap<i32, usize>,
) {
    for pending_log in std::mem::take(&mut state.pending_system_logs) {
        let Some(&computer) = computer_by_beat.get(&pending_log.beat) else {
            continue;
        };
        let items = &mut state.mission.computers[computer].items;
        let has_system_log = items.iter().any(|item| {
            matches!(
                &item.kind,
                ItemKind::SystemLog { action, port, to_computer_idx, is_receiving_conn }
                    if *action == pending_log.spec.entry_type
                        && *port == pending_log.spec.port
                        && *to_computer_idx == pending_log.to_computer
                        && *is_receiving_conn == pending_log.spec.is_receiving_conn
            )
        });

        if !has_system_log {
            items.push(MissionItem::new(
                "",
                ItemKind::SystemLog {
                    action: pending_log.spec.entry_type,
                    port: pending_log.spec.port,
                    to_computer_idx: pending_log.to_computer,
                    is_receiving_conn: pending_log.spec.is_receiving_conn,
                },
            ));
        }
    }
}
