use std::rc::Rc;
use std::time::Duration;

use duplex_scheduler::Clock;
use rustc_hash::FxHashMap;

use super::Vm;
use super::line_profiler::{LineProfile, LineProfiler};
use crate::bytecode::{CodeId, Location};

impl Vm {
    #[inline(always)]
    pub(super) fn push_profile_frame(
        &mut self,
        code: CodeId,
        fallback_kind: ProfileCodeKind<'static>,
    ) {
        let Some(profiler) = &mut self.profiler else {
            return;
        };
        let program = &self.program;

        profiler.push(FunctionKey::Script(code), || {
            let code_block = program.code(code);
            let location = code_block
                .sources
                .iter()
                .flatten()
                .next()
                .map(|source| program.location(*source));
            let kind = code_block
                .name
                .as_deref()
                .map_or(fallback_kind, ProfileCodeKind::NamedFunction);
            let name = kind.create_display_name();

            (name, location)
        });
    }

    #[inline(always)]
    pub(super) fn pop_profile_frame(&mut self) {
        if let Some(profiler) = &mut self.profiler {
            profiler.pop();
        }
    }

    #[inline(always)]
    pub(super) fn push_native_profile(&mut self, label: Option<&'static str>) {
        if let Some(profiler) = &mut self.profiler {
            profiler.push(FunctionKey::Native(label), || {
                (ProfileCodeKind::Native(label).create_display_name(), None)
            });
        }
    }

    #[inline(always)]
    pub(super) fn pop_native_profile(&mut self) {
        if let Some(profiler) = &mut self.profiler {
            profiler.pop();
        }
    }

    pub(super) fn start_profile_wait(&mut self) {
        if let Some(profiler) = &mut self.profiler {
            profiler.start_wait();
        }

        if let Some(profiler) = &mut self.line_profiler {
            profiler.start_wait();
        }
    }

    pub(super) fn finish_profile_wait(&mut self) {
        if let Some(profiler) = &mut self.profiler {
            profiler.finish_wait();
        }

        if let Some(profiler) = &mut self.line_profiler {
            profiler.finish_wait();
        }
    }

    /// Starts measuring calls after the program's first output flush.
    pub(super) fn mark_profile_output(&mut self) {
        if let Some(profiler) = &mut self.profiler
            && !profiler.has_output_mark()
            && self.host.stdout.has_output_batch()
        {
            profiler.mark_output();
        }
    }

    pub(super) fn profile_depth(&self) -> usize {
        self.profiler.as_ref().map_or(0, CallProfiler::depth)
    }

    pub(super) fn truncate_profile(&mut self, depth: usize) {
        if let Some(profiler) = &mut self.profiler {
            profiler.truncate(depth);
        }
    }

    pub fn take_profile(&mut self) -> Option<Profile> {
        let functions = self.profiler.take().map(CallProfiler::take);
        let lines = self.line_profiler.take().map(LineProfiler::take);

        match (functions, lines) {
            (None, None) => None,
            (functions, lines) => Some(
                functions
                    .unwrap_or_else(|| Profile::new(Vec::new()))
                    .with_lines(lines.unwrap_or_default()),
            ),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ProfileFlags(u8);

impl ProfileFlags {
    pub const FUNCTIONS: Self = Self(1);
    pub const LINES: Self = Self(1 << 1);
    pub const NONE: Self = Self(0);

    /// Unknown bits are ignored.
    #[must_use]
    pub const fn from_bits(bits: u8) -> Self {
        Self(bits & (Self::FUNCTIONS.0 | Self::LINES.0))
    }

    #[must_use]
    pub const fn bits(self) -> u8 {
        self.0
    }

    #[must_use]
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0 && other.0 != 0
    }

    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }
}

impl std::ops::BitOr for ProfileFlags {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub functions: Vec<FunctionProfile>,
    pub lines: Vec<LineProfile>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileCodeKind<'a> {
    TopLevel,
    AnonymousFunction,
    Evaluation,
    NamedFunction(&'a str),
    Native(Option<&'a str>),
}

impl ProfileCodeKind<'_> {
    pub fn create_display_name(self) -> String {
        match self {
            Self::TopLevel => "top level".to_owned(),
            Self::AnonymousFunction => "anonymous function".to_owned(),
            Self::Evaluation => "evaluated code".to_owned(),
            Self::NamedFunction(name) => name.to_owned(),
            Self::Native(label) => format!("native {}", label.unwrap_or("anonymous")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionProfile {
    pub name: String,
    pub location: Option<Location>,
    pub calls: u32,
    pub last_call: Duration,
    pub total: Duration,
    pub self_time: Duration,
    pub wait_time: Duration,
    /// The calls and times after the program first showed output; absent when it never did.
    pub after_first_output: Option<CallMeasurement>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CallMeasurement {
    pub calls: u32,
    pub total: Duration,
    pub self_time: Duration,
    pub wait_time: Duration,
}

impl CallMeasurement {
    fn from_profile(profile: &FunctionProfile) -> Self {
        Self {
            calls: profile.calls,
            total: profile.total,
            self_time: profile.self_time,
            wait_time: profile.wait_time,
        }
    }

    fn subtract(self, earlier: Self) -> Self {
        Self {
            calls: self.calls.saturating_sub(earlier.calls),
            total: self.total.saturating_sub(earlier.total),
            self_time: self.self_time.saturating_sub(earlier.self_time),
            wait_time: self.wait_time.saturating_sub(earlier.wait_time),
        }
    }
}

impl Profile {
    #[must_use]
    pub fn new(mut functions: Vec<FunctionProfile>) -> Self {
        functions.sort_by(|left, right| {
            right
                .self_time
                .cmp(&left.self_time)
                .then_with(|| left.name.cmp(&right.name))
                .then_with(|| left.location_order().cmp(&right.location_order()))
        });

        Self {
            functions,
            lines: Vec::new(),
        }
    }

    #[must_use]
    pub fn with_lines(mut self, lines: Vec<LineProfile>) -> Self {
        self.lines = lines;

        self
    }
}

impl FunctionProfile {
    fn location_order(&self) -> Option<(&Rc<str>, u32, u32)> {
        self.location
            .as_ref()
            .map(|location| (&location.uri, location.line, location.character))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum FunctionKey {
    Script(CodeId),
    Native(Option<&'static str>),
}

struct ProfileEntry {
    profile: FunctionProfile,
    active_call_count: u32,
}

struct ActiveCall {
    key: FunctionKey,
    start: Duration,
    /// When the call last started running its own code, after a call it made or a wait.
    resume_time: Duration,
    is_outermost: bool,
}

pub(crate) struct CallProfiler {
    clock: Rc<dyn Clock>,
    start: Duration,
    functions: FxHashMap<FunctionKey, ProfileEntry>,
    stack: Vec<ActiveCall>,
    wait_start: Option<Duration>,
    output_mark: Option<FxHashMap<FunctionKey, CallMeasurement>>,
}

impl CallProfiler {
    pub fn new(clock: Rc<dyn Clock>) -> Self {
        let start = clock.now();

        Self {
            clock,
            start,
            functions: FxHashMap::default(),
            stack: Vec::new(),
            wait_start: None,
            output_mark: None,
        }
    }

    pub const fn has_output_mark(&self) -> bool {
        self.output_mark.is_some()
    }

    pub fn mark_output(&mut self) {
        if self.wait_start.is_none() {
            let now = self.clock.now();

            self.add_top_self_time(now);
        }

        self.output_mark = Some(
            self.functions
                .iter()
                .map(|(key, entry)| (*key, CallMeasurement::from_profile(&entry.profile)))
                .collect(),
        );
    }

    pub fn depth(&self) -> usize {
        self.stack.len()
    }

    /// `describe` names the function the first time it is called.
    fn push(&mut self, key: FunctionKey, describe: impl FnOnce() -> (String, Option<Location>)) {
        let now = self.clock.now();

        self.add_top_self_time(now);

        let last_call = now.saturating_sub(self.start);
        let entry = self.functions.entry(key).or_insert_with(|| {
            let (name, location) = describe();

            ProfileEntry {
                profile: FunctionProfile {
                    name,
                    location,
                    calls: 0,
                    last_call,
                    total: Duration::ZERO,
                    self_time: Duration::ZERO,
                    wait_time: Duration::ZERO,
                    after_first_output: None,
                },
                active_call_count: 0,
            }
        });
        let is_outermost = entry.active_call_count == 0;

        entry.active_call_count = entry.active_call_count.saturating_add(1);
        entry.profile.calls = entry.profile.calls.saturating_add(1);
        entry.profile.last_call = last_call;
        self.stack.push(ActiveCall {
            key,
            start: now,
            resume_time: now,
            is_outermost,
        });
    }

    pub fn pop(&mut self) {
        let now = self.clock.now();

        self.pop_at(now);
    }

    pub fn truncate(&mut self, depth: usize) {
        let now = self.clock.now();

        while self.stack.len() > depth {
            self.pop_at(now);
        }
    }

    fn pop_at(&mut self, now: Duration) {
        let Some(call) = self.stack.pop() else {
            return;
        };

        let profile = self.profile_mut(call.key);

        profile.self_time = profile
            .self_time
            .saturating_add(now.saturating_sub(call.resume_time));

        let entry = self
            .functions
            .get_mut(&call.key)
            .expect("an active call has a profile");

        entry.active_call_count = entry.active_call_count.saturating_sub(1);
        if call.is_outermost {
            entry.profile.total = entry
                .profile
                .total
                .saturating_add(now.saturating_sub(call.start));
        }

        if let Some(parent) = self.stack.last_mut() {
            parent.resume_time = now;
        }
    }

    pub fn start_wait(&mut self) {
        let now = self.clock.now();

        self.add_top_self_time(now);
        self.wait_start = Some(now);
    }

    pub fn finish_wait(&mut self) {
        let now = self.clock.now();
        let Some(start) = self.wait_start.take() else {
            return;
        };
        let native = self
            .stack
            .last()
            .filter(|call| matches!(call.key, FunctionKey::Native(_)))
            .map(|call| call.key);
        let script = self
            .stack
            .iter()
            .rev()
            .find(|call| matches!(call.key, FunctionKey::Script(_)))
            .map(|call| call.key);

        for key in [native, script].into_iter().flatten() {
            let profile = self.profile_mut(key);

            profile.wait_time = profile.wait_time.saturating_add(now.saturating_sub(start));
        }

        if let Some(top) = self.stack.last_mut() {
            top.resume_time = now;
        }
    }

    fn add_top_self_time(&mut self, now: Duration) {
        let Some(call) = self.stack.last_mut() else {
            return;
        };
        let key = call.key;
        let self_duration = now.saturating_sub(call.resume_time);

        call.resume_time = now;

        let profile = self.profile_mut(key);

        profile.self_time = profile.self_time.saturating_add(self_duration);
    }

    fn profile_mut(&mut self, key: FunctionKey) -> &mut FunctionProfile {
        &mut self
            .functions
            .get_mut(&key)
            .expect("an active call has a profile")
            .profile
    }

    pub fn take(mut self) -> Profile {
        self.truncate(0);

        let mark = self.output_mark.take();

        Profile::new(
            self.functions
                .into_iter()
                .map(|(key, entry)| {
                    let mut profile = entry.profile;

                    profile.after_first_output = mark.as_ref().map(|mark| {
                        CallMeasurement::from_profile(&profile)
                            .subtract(mark.get(&key).copied().unwrap_or_default())
                    });

                    profile
                })
                .collect(),
        )
    }
}
