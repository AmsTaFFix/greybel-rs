use crate::{LogAction, NetworkKind, TIME_SCALE};

pub const ACTIVE_TRACE_SECONDS: u32 = 900;
pub const PASSIVE_NEXT_ADMIN_MS: u64 = 30_000;
pub const PASSIVE_BOUNCE_MS: u64 = 60_000;
pub const PASSIVE_BASE_MS: u64 = 900_000;
pub const MAX_PASSIVE_TRACES: usize = 32;
pub const MAX_STRIKES: u8 = 3;

/// `exp_pcs` is zero when there is no administrator.
#[must_use]
pub fn is_trace_trigger(kind: NetworkKind, exp_pcs: u32, action: LogAction) -> bool {
    let (mut triggers, min_exp): (Vec<LogAction>, u32) = match kind {
        NetworkKind::Police | NetworkKind::Bank | NetworkKind::HackShop | NetworkKind::Neurobox => {
            (
                vec![LogAction::Shell, LogAction::Remove, LogAction::Download],
                0,
            )
        }
        NetworkKind::Residential => (vec![LogAction::Remove], 5),
        _ => (vec![LogAction::Remove, LogAction::Download], 0),
    };

    if exp_pcs < min_exp {
        return false;
    }

    if exp_pcs > 7 {
        triggers.push(LogAction::Shell);
    }

    triggers.contains(&action)
}

#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "ActiveTraceSystem.StartActiveTrace computes trace time with C# floats"
)]
pub fn calculate_active_trace_seconds(bounces: u32, exp_pcs: u32) -> f32 {
    bounces as f32 * (ACTIVE_TRACE_SECONDS as f32 / exp_pcs as f32)
}

#[must_use]
pub fn calculate_passive_trace_delay_ms(exp_pcs: u32) -> u64 {
    PASSIVE_BASE_MS / u64::from(exp_pcs.max(1))
}

#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "ActiveTraceSystem.StartActiveTrace converts the positive trace duration to integral seconds"
)]
pub fn calculate_active_trace_end(now: u64, bounces: u32, exp_pcs: u32) -> Option<u64> {
    let seconds = calculate_active_trace_seconds(bounces, exp_pcs).ceil();

    seconds
        .is_finite()
        .then(|| now + seconds as u64 * TIME_SCALE)
}

/// `queue_len` counts the computers left after the front is taken off.
#[must_use]
pub const fn has_admin_requeue_capacity(queue_len: usize) -> bool {
    queue_len < MAX_PASSIVE_TRACES - 1
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PassiveStage {
    #[default]
    Wait,
    Read,
    Bounce,
}

impl PassiveStage {
    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::Wait => 0,
            Self::Read => 1,
            Self::Bounce => 2,
        }
    }

    #[must_use]
    pub const fn from_code(code: u8) -> Self {
        match code {
            0 => Self::Wait,
            1 => Self::Read,
            _ => Self::Bounce,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StrikeCount {
    pub count: u8,
    pub visible: u8,
}

#[must_use]
pub fn add_strike(strikes: u8) -> StrikeCount {
    let strikes = strikes + 1;

    StrikeCount {
        count: if strikes >= MAX_STRIKES { 0 } else { strikes },
        visible: strikes.min(MAX_STRIKES),
    }
}
