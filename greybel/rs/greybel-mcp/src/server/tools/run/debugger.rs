use std::collections::BTreeMap;
use std::time::Duration;

use greybel_documents::Uri;
use greybel_documents_fs_provider::FsProvider;
use greybel_runtime::protocol::{LaunchFailure, SourceBreakpoint};

use crate::server::program::{Outcome, Program, ProgramEvent, ServerRuntime, StopReport};

pub struct DebugRun {
    breakpoints: BTreeMap<Uri, Vec<SourceBreakpoint>>,
    report: StopReport,
}

impl DebugRun {
    pub const DEFAULT_STOPS: u32 = 20;
    pub const MAX_STOPS: u32 = 100;

    pub fn new(
        breakpoints: BTreeMap<Uri, Vec<SourceBreakpoint>>,
        watch: Vec<String>,
        max_stops: Option<u32>,
        include_locals: bool,
    ) -> Self {
        Self {
            breakpoints,
            report: StopReport::new(
                watch,
                max_stops
                    .unwrap_or(Self::DEFAULT_STOPS)
                    .clamp(1, Self::MAX_STOPS),
                include_locals,
            ),
        }
    }

    pub async fn run(
        mut self,
        program: &Program,
        environment: &ServerRuntime,
        timeout: Duration,
    ) -> Result<(String, Outcome), LaunchFailure> {
        let runtime = program.start_runtime(environment).await?;

        for (uri, lines) in &self.breakpoints {
            let verification = runtime
                .runtime()
                .set_breakpoints(&uri.to_string(), lines)
                .await;

            self.report
                .add_breakpoint_rejections(&FsProvider::display_path(uri), &verification);
        }

        let mut program_run = runtime.launch(&program.launch);
        let mut execution_budget = timeout;
        let outcome = loop {
            let wait_start = tokio::time::Instant::now();

            let event = program_run.next_event(wait_start + execution_budget).await;

            self.report
                .add_resolutions(program_run.take_breakpoint_resolutions());

            match event {
                ProgramEvent::Exit(exit) => break program_run.create_final_outcome(exit, false),
                ProgramEvent::Stop(notice) => {
                    execution_budget = execution_budget.saturating_sub(wait_start.elapsed());

                    let messages = notice.location.as_ref().map_or_else(Vec::new, |location| {
                        program_run.take_line_messages(&location.uri, location.line)
                    });

                    self.report
                        .add_stop(program_run.runtime(), &notice, &messages)
                        .await;

                    if self.report.is_full() {
                        for uri in self.breakpoints.keys() {
                            program_run
                                .runtime()
                                .set_breakpoints(&uri.to_string(), &[])
                                .await;
                        }
                    }

                    program_run.runtime().resume();
                }
                ProgramEvent::Input(request) => request.cancel(),
                ProgramEvent::Deadline => {
                    let exit = program_run.terminate().await;

                    break program_run.create_final_outcome(exit, true);
                }
            }
        };

        self.report
            .add_reports(program_run.take_breakpoint_reports(), &self.breakpoints);

        Ok((self.report.text(), outcome))
    }
}
