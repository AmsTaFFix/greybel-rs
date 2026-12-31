use typedef_core::{FieldAccess, FieldMetadata, ValueRef};

use super::{GreybelNotification, PID_TAG, WindowPidKind};

/// Matches TypeScript `GreyHackResponse.getPID` for internal bash and windowless notifications.
const INTERNAL_BASH_PID: i32 = -10;
const CONTEXT_ID: &str = "context_id";
const SESSION_ID: &str = "session_id";

impl GreybelNotification {
    #[must_use]
    pub fn context_id(&self) -> Option<&str> {
        self.find_field(CONTEXT_ID)?.text()
    }

    #[must_use]
    pub fn session_id(&self) -> Option<&str> {
        self.find_field(SESSION_ID)?.text()
    }

    #[must_use]
    pub fn window_pids(&self) -> WindowPidKind<'_> {
        let Some(window) = FieldMetadata::find_by_tag(self.fields(), PID_TAG) else {
            return WindowPidKind::None;
        };

        match self.find_field(window.name) {
            Some(ValueRef::Integer(pid)) => {
                i32::try_from(pid).map_or(WindowPidKind::None, WindowPidKind::One)
            }
            Some(ValueRef::List(pids)) => WindowPidKind::List(
                pids.iter()
                    .filter_map(|pid| pid.integer().and_then(|pid| i32::try_from(pid).ok()))
                    .collect(),
            ),
            Some(ValueRef::Bytes(payload)) => WindowPidKind::Payload(payload),
            _ => WindowPidKind::None,
        }
    }

    #[must_use]
    pub fn matches_pid(&self, pid: i32) -> bool {
        match self.window_pids() {
            WindowPidKind::None => pid == INTERNAL_BASH_PID,
            WindowPidKind::One(own) => own == pid || (pid == INTERNAL_BASH_PID && own == -1),
            pids => pids.contains(pid),
        }
    }

    #[must_use]
    pub fn belongs_to_context(&self, context_id: &str, terminal_pid: i32) -> bool {
        self.context_id() == Some(context_id) || self.matches_pid(terminal_pid)
    }
}
