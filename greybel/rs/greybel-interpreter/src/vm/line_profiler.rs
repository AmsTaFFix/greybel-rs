use std::rc::Rc;
use std::time::Duration;

use duplex_scheduler::Clock;
use rustc_hash::FxHashMap;

use crate::bytecode::{CodeId, FileId, Location, Program};

/// Source-line execution time; awaited calls such as `wait` are excluded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineProfile {
    pub location: Location,
    /// Times execution entered the line from another line.
    pub hits: u64,
    pub self_time: Duration,
}

type LineKey = (FileId, u32);

/// Reads the clock only when execution changes source lines.
pub(crate) struct LineProfiler {
    clock: Rc<dyn Clock>,
    lines: FxHashMap<LineKey, LineProfile>,
    code_lines: FxHashMap<CodeId, Rc<[Option<LineKey>]>>,
    current_code: Option<(CodeId, Rc<[Option<LineKey>]>)>,
    current_line: Option<LineKey>,
    resume_time: Duration,
    is_wait_active: bool,
}

impl LineProfiler {
    pub fn new(clock: Rc<dyn Clock>) -> Self {
        let resume_time = clock.now();

        Self {
            clock,
            lines: FxHashMap::default(),
            code_lines: FxHashMap::default(),
            current_code: None,
            current_line: None,
            resume_time,
            is_wait_active: false,
        }
    }

    #[inline(always)]
    pub fn step(&mut self, program: &Program, code: CodeId, ip: usize) {
        let line = match &self.current_code {
            Some((current, lines)) if *current == code => lines.get(ip).copied().flatten(),
            _ => self.switch_code(program, code).get(ip).copied().flatten(),
        };

        if let Some(line) = line
            && self.current_line != Some(line)
        {
            self.enter_line(line);
        }
    }

    #[cold]
    fn switch_code(&mut self, program: &Program, code: CodeId) -> Rc<[Option<LineKey>]> {
        let lines = Rc::clone(self.code_lines.entry(code).or_insert_with(|| {
            program
                .code(code)
                .sources
                .iter()
                .map(|source| {
                    source.map(|source| {
                        let location = program.location(source);
                        let key = (source.file, location.line);

                        self.lines.entry(key).or_insert_with(|| LineProfile {
                            location: Location {
                                character: 0,
                                ..location
                            },
                            hits: 0,
                            self_time: Duration::ZERO,
                        });

                        key
                    })
                })
                .collect()
        }));

        self.current_code = Some((code, Rc::clone(&lines)));

        lines
    }

    fn enter_line(&mut self, line: LineKey) {
        let now = self.clock.now();

        self.charge_current_line(now);
        self.current_line = Some(line);
        self.resume_time = now;

        if let Some(profile) = self.lines.get_mut(&line) {
            profile.hits = profile.hits.saturating_add(1);
        }
    }

    fn charge_current_line(&mut self, now: Duration) {
        if self.is_wait_active {
            return;
        }

        if let Some(profile) = self.current_line.and_then(|line| self.lines.get_mut(&line)) {
            profile.self_time = profile
                .self_time
                .saturating_add(now.saturating_sub(self.resume_time));
        }
    }

    pub fn start_wait(&mut self) {
        let now = self.clock.now();

        self.charge_current_line(now);
        self.is_wait_active = true;
    }

    pub fn finish_wait(&mut self) {
        self.is_wait_active = false;
        self.resume_time = self.clock.now();
    }

    /// The lines that ran, by descending self time, then by file and line.
    pub fn take(mut self) -> Vec<LineProfile> {
        let now = self.clock.now();

        self.charge_current_line(now);

        let mut lines: Vec<LineProfile> = self
            .lines
            .into_values()
            .filter(|line| line.hits > 0)
            .collect();

        lines.sort_by(|left, right| {
            right
                .self_time
                .cmp(&left.self_time)
                .then_with(|| left.location.uri.cmp(&right.location.uri))
                .then_with(|| left.location.line.cmp(&right.location.line))
        });

        lines
    }
}
