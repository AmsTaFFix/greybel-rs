use std::cell::{Cell, RefCell};
use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::{ProfileCodeKind, Vm};
use crate::bytecode::Location;
use crate::value::Value;

#[derive(Debug, Default)]
pub struct DebugControl {
    breakpoints: RefCell<FxHashMap<Rc<str>, FxHashSet<u32>>>,
    pause_request: Cell<bool>,
    stop_depth: Cell<Option<usize>>,
    stop_reason: Cell<StopReason>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum StopReason {
    #[default]
    Step,
    Breakpoint,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepMode {
    Into,
    Over,
    Out,
}

impl DebugControl {
    #[must_use]
    pub fn new() -> Rc<Self> {
        Rc::new(Self::default())
    }

    pub fn set_breakpoints(&self, uri: &str, lines: impl IntoIterator<Item = u32>) {
        let lines: FxHashSet<u32> = lines.into_iter().collect();
        let mut breakpoints = self.breakpoints.borrow_mut();

        if lines.is_empty() {
            breakpoints.remove(uri);
        } else {
            breakpoints.insert(Rc::from(uri), lines);
        }
    }

    pub fn pause(&self) {
        self.pause_request.set(true);
        self.stop_depth.set(Some(usize::MAX));
    }

    pub fn step(&self, mode: StepMode, depth: usize) {
        self.pause_request.set(false);
        self.stop_depth.set(Some(match mode {
            StepMode::Into => usize::MAX,
            StepMode::Over => depth,
            StepMode::Out => depth.saturating_sub(1),
        }));
    }

    pub fn resume(&self) {
        self.pause_request.set(false);
        self.stop_depth.set(None);
    }

    #[must_use]
    pub fn stop_reason(&self) -> StopReason {
        self.stop_reason.get()
    }

    fn check_pause(&self) -> bool {
        let pause_request = self.pause_request.replace(false);

        if pause_request {
            self.stop_depth.set(None);
            self.stop_reason.set(StopReason::Step);
        }

        pause_request
    }

    fn check_stop(&self, depth: usize, location: impl FnOnce() -> Option<Location>) -> bool {
        if self
            .stop_depth
            .get()
            .is_some_and(|stop_depth| depth <= stop_depth)
        {
            self.pause_request.set(false);
            self.stop_depth.set(None);
            self.stop_reason.set(StopReason::Step);

            return true;
        }

        let breakpoints = self.breakpoints.borrow();
        let at_breakpoint = !breakpoints.is_empty()
            && location().is_some_and(|location| {
                breakpoints
                    .get(&location.uri)
                    .is_some_and(|lines| lines.contains(&location.line))
            });

        if at_breakpoint {
            self.stop_reason.set(StopReason::Breakpoint);
        }

        at_breakpoint
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameView {
    pub name: String,
    pub location: Option<Location>,
    pub start: Option<Location>,
}

impl Vm {
    pub fn set_debug_control(&mut self, control: Rc<DebugControl>) {
        self.debug = Some(control);
    }

    #[must_use]
    pub fn depth(&self) -> usize {
        self.host.context_stack.stack_frame_count + self.calls.frames.len()
    }

    #[must_use]
    pub fn frames(&self) -> Vec<FrameView> {
        self.all_frames()
            .map(|(frame, _)| {
                let code = self.program.code(frame.code);
                let kind = code.name.as_deref().map_or(
                    ProfileCodeKind::AnonymousFunction,
                    ProfileCodeKind::NamedFunction,
                );

                FrameView {
                    name: kind.create_display_name(),
                    location: self.frame_location(frame),
                    start: code
                        .sources
                        .iter()
                        .flatten()
                        .next()
                        .map(|source| self.program.location(*source)),
                }
            })
            .collect()
    }

    #[must_use]
    pub fn frame_locals(&self, index: usize) -> Vec<(Value, Value)> {
        let Some((frame, calls)) = self.all_frames().nth(index) else {
            return Vec::new();
        };
        let mut locals: Vec<(Value, Value)> = Vec::new();
        let mut add = |name: &Value, value: &Value| {
            if !locals
                .iter()
                .any(|(local, _)| local.as_str().is_some() && local.as_str() == name.as_str())
            {
                locals.push((name.clone(), value.clone()));
            }
        };

        for (name, value) in [
            (&self.keys.self_key, &frame.self_value),
            (&self.keys.super_key, &frame.super_value),
        ] {
            if let Some(value) = value {
                add(name.value(), value);
            }
        }

        if let (Some(base), Some(slots)) = (frame.slot_base, &self.program.code(frame.code).slots) {
            for (name, value) in slots.names.iter().zip(&calls.slots[base..]) {
                if let Some(value) = value {
                    add(name.value(), value);
                }
            }
        }

        if let Some(map) = frame.locals {
            for (name, value) in map.entries(&self.heap) {
                add(name, value);
            }
        }

        locals
    }

    pub(super) fn check_debug_pause(&self) -> bool {
        self.debug
            .as_ref()
            .is_some_and(|control| control.check_pause())
    }

    pub(super) fn check_debug_stop(&self) -> bool {
        let Some(control) = &self.debug else {
            return false;
        };

        control.check_stop(self.depth(), || self.frame_location(self.frame()))
    }

    pub(super) fn take_debug_control(&mut self) -> Option<Rc<DebugControl>> {
        self.debug.take()
    }

    pub(super) fn restore_debug_control(&mut self, control: Option<Rc<DebugControl>>) {
        self.debug = control;
    }
}
