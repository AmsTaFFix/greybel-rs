use greyhack_world_effects::Event;

use crate::ComputerId;

/// Before the clock advances.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockAdvance;

impl Event for ClockAdvance {}

/// After the clock advanced and routines ran.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockAdvanceEnd;

impl Event for ClockAdvanceEnd {}

/// Connections close (`HelperScript.CheckBreakConnecion`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RebootEvent {
    pub computer: ComputerId,
}

impl Event for RebootEvent {}
