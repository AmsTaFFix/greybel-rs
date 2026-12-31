use std::collections::BTreeMap;
use std::fmt::Write as _;

use greybel_documents::Uri;
use greybel_documents_fs_provider::FsProvider;
use greybel_runtime::protocol::{
    Breakpoint, BreakpointReport, BreakpointResolution, SourceBreakpoint, StopNotice, StopReason,
};
use greybel_runtime_client::RuntimeClient;

use crate::server::request::Location;

struct BreakpointStatus {
    file: String,
    breakpoint: Breakpoint,
}

struct BreakpointReach {
    file: String,
    request_line: u32,
    reach_count: u32,
    hit_count: u32,
    condition: Option<String>,
}

impl BreakpointReach {
    fn describe(&self) -> String {
        let place = format!(
            "Breakpoint {}:{} was reached {} times",
            self.file, self.request_line, self.reach_count
        );

        match &self.condition {
            Some(condition) if self.hit_count == 0 => {
                format!("{place}; its condition {condition} was never true.")
            }
            Some(condition) => format!(
                "{place}; its condition {condition} was true {} times.",
                self.hit_count
            ),
            None => format!("{place}."),
        }
    }
}

#[derive(Default)]
pub struct WatchOptions {
    pub expressions: Vec<String>,
    pub include_locals: bool,
}

impl WatchOptions {
    pub fn new(expressions: Vec<String>, include_locals: bool) -> Self {
        Self {
            expressions,
            include_locals,
        }
    }
}

pub struct StopReport {
    watch: Vec<String>,
    breakpoints: Vec<BreakpointStatus>,
    reaches: Vec<BreakpointReach>,
    max_stops: u32,
    include_locals: bool,
    stops: u32,
    stops_after_limit: u32,
    text: String,
}

impl StopReport {
    const VALUE_LIMIT: usize = 200;
    const VARIABLE_LIMIT: usize = 40;

    pub fn new(watch: Vec<String>, max_stops: u32, include_locals: bool) -> Self {
        Self {
            watch,
            breakpoints: Vec::new(),
            reaches: Vec::new(),
            max_stops,
            include_locals,
            stops: 0,
            stops_after_limit: 0,
            text: String::new(),
        }
    }

    pub fn add_breakpoints(&mut self, file: &str, breakpoints: &[Breakpoint]) {
        for breakpoint in breakpoints {
            self.write_rejection(file, breakpoint);
            self.write_move(file, breakpoint);
            self.breakpoints.push(BreakpointStatus {
                file: file.to_owned(),
                breakpoint: breakpoint.clone(),
            });
        }
    }

    pub fn add_breakpoint_rejections(&mut self, file: &str, breakpoints: &[Breakpoint]) {
        for breakpoint in breakpoints {
            self.write_rejection(file, breakpoint);
        }
    }

    pub fn add_resolutions(&mut self, resolutions: Vec<BreakpointResolution<'static>>) {
        for resolution in resolutions {
            let file = Self::format_file(&resolution.uri);

            self.add_breakpoints(&file, &resolution.breakpoints);
        }
    }

    pub fn add_reports(
        &mut self,
        reports: Vec<BreakpointReport<'static>>,
        requests: &BTreeMap<Uri, Vec<SourceBreakpoint>>,
    ) {
        for report in reports {
            let file = Self::format_file(&report.uri);
            let sources = requests
                .iter()
                .find(|(uri, _)| uri.to_string() == *report.uri)
                .map(|(_, sources)| sources.as_slice())
                .unwrap_or_default();

            for count in report.breakpoints.iter() {
                let condition = sources
                    .iter()
                    .find(|source| source.line == count.request_line)
                    .and_then(|source| source.condition.as_deref())
                    .filter(|condition| !condition.trim().is_empty())
                    .map(str::to_owned);

                self.reaches.push(BreakpointReach {
                    file: file.clone(),
                    request_line: count.request_line,
                    reach_count: count.reach_count,
                    hit_count: count.hit_count,
                    condition,
                });
            }
        }
    }

    pub fn format_resolutions(resolutions: Vec<BreakpointResolution<'static>>) -> String {
        let mut report = Self::new(Vec::new(), 1, false);

        for resolution in resolutions {
            let file = Self::format_file(&resolution.uri);

            for breakpoint in resolution.breakpoints.iter() {
                report.write_rejection(&file, breakpoint);
                report.write_move(&file, breakpoint);
            }
        }

        report.text.trim().to_owned()
    }

    fn format_file(uri: &str) -> String {
        Uri::parse(uri).map_or_else(|_| uri.to_owned(), |uri| FsProvider::display_path(&uri))
    }

    fn write_rejection(&mut self, file: &str, breakpoint: &Breakpoint) {
        if breakpoint.verified {
            return;
        }

        let reason = breakpoint
            .message
            .as_deref()
            .unwrap_or("the runtime rejected it");

        let _ = writeln!(
            self.text,
            "Breakpoint {file}:{} can't stop: {reason}.",
            breakpoint.request_line.unwrap_or(breakpoint.line)
        );
    }

    fn write_move(&mut self, file: &str, breakpoint: &Breakpoint) {
        let request_line = breakpoint.request_line.unwrap_or(breakpoint.line);

        if breakpoint.verified && request_line != breakpoint.line {
            let _ = writeln!(
                self.text,
                "Breakpoint {file}:{request_line} stops at line {}.",
                breakpoint.line
            );
        }
    }

    pub const fn is_full(&self) -> bool {
        self.stops >= self.max_stops
    }

    pub async fn add_stop(
        &mut self,
        controller: &RuntimeClient,
        notice: &StopNotice,
        messages: &[String],
    ) {
        if notice.reason == StopReason::Entry {
            return;
        }

        if self.is_full() {
            self.stops_after_limit += 1;

            return;
        }

        self.stops += 1;

        let description =
            Self::describe(controller, notice, &self.watch, self.include_locals).await;
        let _ = write!(self.text, "\nStop {} {description}", self.stops);

        for message in messages {
            let _ = write!(self.text, "\n  {message}");
        }
    }

    pub async fn describe(
        controller: &RuntimeClient,
        notice: &StopNotice,
        watch: &[String],
        include_locals: bool,
    ) -> String {
        let mut text = String::new();
        let place = notice.location.as_ref().map_or_else(
            || "an unknown location".to_owned(),
            |location| {
                Location {
                    uri: &location.uri,
                    line: location.line,
                    character: location.character,
                }
                .to_string()
            },
        );
        let _ = write!(
            text,
            "at {place} ({}).",
            Self::to_reason_text(notice.reason)
        );

        let Ok(frames) = controller.stack_trace().await else {
            return text;
        };

        if frames.len() > 1 {
            let calls: Vec<String> = frames
                .iter()
                .map(|frame| {
                    frame.location.as_ref().map_or_else(
                        || frame.name.clone(),
                        |location| {
                            format!(
                                "{} ({})",
                                frame.name,
                                Location {
                                    uri: &location.uri,
                                    line: location.line,
                                    character: location.character,
                                }
                            )
                        },
                    )
                })
                .collect();

            let _ = write!(text, "\n  Calls: {}", calls.join(" <- "));
        }

        if include_locals
            && let Some(frame) = frames.first()
            && let Ok(scopes) = controller.scopes(frame.id).await
            && let Some(scope) = scopes.first()
            && let Ok(variables) = controller.variables(scope.reference).await
        {
            let _ = write!(text, "\n  {}:", scope.name);

            for variable in variables.iter().take(Self::VARIABLE_LIMIT) {
                let _ = write!(
                    text,
                    "\n    {} = {} ({})",
                    variable.name,
                    Self::shorten(&variable.value),
                    variable.type_name
                );
            }

            if variables.len() > Self::VARIABLE_LIMIT {
                let _ = write!(
                    text,
                    "\n    ... and {} more",
                    variables.len() - Self::VARIABLE_LIMIT
                );
            }
        }

        for expression in watch {
            let value = match controller.evaluate(expression.clone()).await {
                Ok(Some(evaluation)) => Self::shorten(&evaluation.value),
                Ok(None) => "(a statement)".to_owned(),
                Err(failure) => format!("error: {failure}"),
            };

            let _ = write!(text, "\n  watch {expression} = {value}");
        }

        text
    }

    pub fn text(&self) -> String {
        let mut text = if self.stops == 0 {
            format!("{}The program didn't stop.\n", self.text)
        } else {
            format!("{}\n\n", self.text.trim_start())
        };

        for status in self
            .breakpoints
            .iter()
            .filter(|status| status.breakpoint.verified)
        {
            let breakpoint = &status.breakpoint;
            let request_line = breakpoint.request_line.unwrap_or(breakpoint.line);
            let reach = self
                .reaches
                .iter()
                .find(|reach| reach.file == status.file && reach.request_line == request_line);

            match reach {
                Some(reach) if reach.reach_count > 0 => {
                    let _ = writeln!(text, "{}", reach.describe());
                }
                None if self.stops > 0 => {}
                _ => {
                    let location = if request_line == breakpoint.line {
                        String::new()
                    } else {
                        format!(" at {}:{}", status.file, breakpoint.line)
                    };
                    let _ = writeln!(
                        text,
                        "Breakpoint {}:{} resolved to a statement{} and was never reached.",
                        status.file, request_line, location
                    );
                }
            }
        }

        let mut text = text.trim_end().to_owned();

        if self.is_full() {
            let _ = write!(
                text,
                "\n\nThe breakpoints were removed after stop {}.",
                self.max_stops
            );
        }

        if self.stops_after_limit > 0 {
            let _ = write!(
                text,
                " {} later `debugger` stops weren't shown.",
                self.stops_after_limit
            );
        }

        text
    }

    fn shorten(value: &str) -> String {
        if value.chars().count() > Self::VALUE_LIMIT {
            format!(
                "{}...",
                value.chars().take(Self::VALUE_LIMIT).collect::<String>()
            )
        } else {
            value.to_owned()
        }
    }

    pub const fn to_reason_text(reason: StopReason) -> &'static str {
        match reason {
            StopReason::Entry => "entry",
            StopReason::Breakpoint => "breakpoint",
            StopReason::Debugger => "debugger statement",
            StopReason::Step => "step",
            StopReason::Pause => "pause",
        }
    }
}
