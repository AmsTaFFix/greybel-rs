use std::collections::BTreeMap;
use std::time::Duration;

use greybel_runtime::protocol::LaunchFailure;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::{tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;

use super::run::GameEstimate;
use crate::server::Server;
use crate::server::program::Program;
use crate::server::request::{
    LaunchFailureText, RequestError, RequestProject, SourceDocument, into_tool_contents,
};

#[derive(Debug, thiserror::Error)]
enum BenchmarkError {
    #[error(transparent)]
    Request(#[from] RequestError),
    #[error("{}", LaunchFailureText(failure))]
    Launch { failure: LaunchFailure },
    #[error("`iterations` takes from 1 to {}.", BenchmarkRequest::MAX_ITERATIONS)]
    Iterations,
    #[error(
        "The benchmark didn't finish, so nothing was measured.\n{summary}\n\nTerminal:\n{screen}"
    )]
    MissingMeasurement { summary: String, screen: String },
}

into_tool_contents!(BenchmarkError);

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BenchmarkRequest {
    /// Code run once before timing, such as data the body reads; it may `import_code` project files by their path from
    /// the project folder.
    #[serde(default)]
    pub setup: String,
    /// Code timed per iteration at the top level, with `i` counting iterations from 1; it must not print every
    /// iteration.
    pub body: String,
    /// Iterations to time, from 1 to 10,000,000; by default the count grows until the body takes 0.2 s (1 s in the
    /// game).
    pub iterations: Option<u64>,
    /// Times the snippet in Grey Hack through the message hook instead of the simulator; needs `--allow-game`.
    #[serde(default)]
    pub in_game: bool,
    /// Execution timeout in seconds: default 60, maximum 120.
    pub timeout_seconds: Option<f64>,
}

impl BenchmarkRequest {
    const MARKER: &str = "greybel-benchmark ";
    const MAX_ITERATIONS: u64 = 10_000_000;
    const START_ITERATIONS: u64 = 1_000;
    const TIMEOUT: Duration = Duration::from_secs(60);

    fn generate_code(&self) -> Result<String, BenchmarkError> {
        let (start, has_iteration_count) = match self.iterations {
            Some(count) if (1..=Self::MAX_ITERATIONS).contains(&count) => (count, 1),
            Some(_) => return Err(BenchmarkError::Iterations),
            None => (Self::START_ITERATIONS, 0),
        };
        let target = if self.in_game { 1.0 } else { 0.2 };

        Ok(format!(
            "{setup}\n\
             __benchmark_n = {start}\n\
             while true\n\
             __benchmark_t = time\n\
             i = 0\n\
             while i < __benchmark_n\n\
             i = i + 1\n\
             end while\n\
             __benchmark_empty = time - __benchmark_t\n\
             __benchmark_t = time\n\
             i = 0\n\
             while i < __benchmark_n\n\
             i = i + 1\n\
             {body}\n\
             end while\n\
             __benchmark_body = time - __benchmark_t\n\
             if {has_iteration_count} or __benchmark_body >= {target} or __benchmark_n >= {max} then break\n\
             __benchmark_n = __benchmark_n * 10\n\
             end while\n\
             print(\"{marker}\" + __benchmark_n + \" \" + __benchmark_empty + \" \" + __benchmark_body)",
            setup = self.setup,
            body = self.body,
            max = Self::MAX_ITERATIONS,
            marker = Self::MARKER,
        ))
    }
}

struct SnippetLayout {
    setup_count: usize,
    body_start: usize,
    body_count: usize,
}

impl SnippetLayout {
    /// The generated loop's lines from the end of `setup` to the start of `body`.
    const BODY_OFFSET: usize = 13;
    const PROGRAM_NAME: &str = "code.src";

    fn new(setup: &str, body: &str) -> Self {
        let setup_count = setup.split('\n').count();

        Self {
            setup_count,
            body_start: setup_count + Self::BODY_OFFSET,
            body_count: body.split('\n').count(),
        }
    }

    fn describe(&self, line: usize) -> String {
        if line <= self.setup_count {
            format!("`setup` line {line}")
        } else if (self.body_start..self.body_start + self.body_count).contains(&line) {
            format!("`body` line {}", line - self.body_start + 1)
        } else {
            "the benchmark loop".to_owned()
        }
    }

    fn relabel(&self, text: &str) -> String {
        let mut result = String::new();
        let mut remainder = text;

        while let Some(index) = remainder.find(Self::PROGRAM_NAME) {
            let path_start = remainder[..index]
                .rfind(|character: char| character.is_whitespace() || character == '[')
                .map_or(0, |separator| separator + 1);
            let after = &remainder[index + Self::PROGRAM_NAME.len()..];
            let Some((line, tail)) = after
                .strip_prefix(':')
                .or_else(|| after.strip_prefix(" line "))
                .and_then(Self::split_index)
            else {
                result.push_str(&remainder[..index + Self::PROGRAM_NAME.len()]);
                remainder = after;

                continue;
            };

            result.push_str(&remainder[..path_start]);
            result.push_str(&self.describe(line));
            remainder = tail
                .strip_prefix(':')
                .and_then(Self::split_index)
                .map_or(tail, |(_, tail)| tail);
        }

        result.push_str(remainder);

        result
    }

    fn split_index(text: &str) -> Option<(usize, &str)> {
        let digit_count = text.chars().take_while(char::is_ascii_digit).count();

        Some((text[..digit_count].parse().ok()?, &text[digit_count..]))
    }
}

struct Measurement {
    iterations: u64,
    empty: f64,
    body: f64,
}

impl Measurement {
    fn parse(lines: &[String]) -> Option<Self> {
        let line = lines
            .iter()
            .rev()
            .find_map(|line| line.trim().strip_prefix(BenchmarkRequest::MARKER))?;
        let mut parts = line.split_whitespace();

        Some(Self {
            iterations: parts.next()?.parse().ok()?,
            empty: parts.next()?.parse().ok()?,
            body: parts.next()?.parse().ok()?,
        })
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "iteration counts are at most 10,000,000"
    )]
    fn per_iteration(&self) -> Duration {
        Duration::from_secs_f64(((self.body - self.empty) / self.iterations as f64).max(0.0))
    }

    fn format(&self, is_game: bool, is_game_available: bool) -> String {
        let per_iteration = self.per_iteration();
        let place = if is_game {
            "measured in Grey Hack"
        } else {
            "in the simulator"
        };
        let mut text = format!(
            "Benchmark: {} iterations; timed loop {:.2} ms, empty loop {:.2} ms.\nPer iteration: {:.3} µs {place}, \
             the empty loop's cost removed.",
            self.iterations,
            self.body * 1000.0,
            self.empty * 1000.0,
            per_iteration.as_secs_f64() * 1_000_000.0
        );

        if !is_game {
            if is_game_available {
                text.push_str(&GameEstimate::format_time_estimate_brief(per_iteration));
            } else {
                text.push_str(
                    "\nGrey Hack estimate per iteration, simulated time × the slowdown measured for each workload \
                     (not a game measurement):",
                );
                text.push_str(&GameEstimate::format_time_estimates(per_iteration));
            }
        }

        text
    }
}

#[tool_router(router = benchmark_router, vis = "pub(in crate::server)")]
impl Server {
    #[tool(
        description = "Times a GreyScript snippet: runs `setup` once, then `body` in a loop, and reports the time per iteration without the loop's cost; simulated runs add a Grey Hack estimate, while `in_game` measures in Grey Hack."
    )]
    async fn benchmark(
        &self,
        Parameters(params): Parameters<BenchmarkRequest>,
    ) -> Result<String, BenchmarkError> {
        let code = params.generate_code()?;
        let source = SourceDocument::Code(code).into_documents();
        let project = RequestProject::open(&source.0, None)?;
        let place = self.resolve_place(params.in_game)?;
        let timeout = params
            .timeout_seconds
            .map_or(BenchmarkRequest::TIMEOUT, |seconds| {
                Program::resolve_timeout(Some(seconds))
            });
        let program = Program::new(&project, source, place, BTreeMap::new(), Vec::new(), false);
        let outcome = program.run(&self.runtime, timeout).await;
        let summary =
            outcome
                .format_summary(timeout)
                .map_err(|failure| BenchmarkError::Launch {
                    failure: failure.clone(),
                })?;

        let lines = SnippetLayout::new(&params.setup, &params.body);
        let is_game_available = !params.in_game && self.is_game_available().await;

        Measurement::parse(&outcome.rich_lines)
            .map(|measurement| {
                let text = measurement.format(params.in_game, is_game_available);

                match outcome.describe_window_cover() {
                    Some(note) => format!("{text}\n{note}"),
                    None => text,
                }
            })
            .ok_or(BenchmarkError::MissingMeasurement {
                summary: lines.relabel(&summary),
                screen: lines.relabel(&outcome.screen),
            })
    }
}
