use std::fmt::Write as _;
use std::time::Duration;

use greybel_runtime::protocol::LaunchFailure;
use tokio::time::Instant;

use crate::server::program::{Outcome, Program, RuntimeEnvironment, ServerRuntime};
use crate::server::request::LaunchFailureText;

#[derive(Default)]
pub struct ProgramGroup {
    members: Vec<GroupMember>,
}

struct GroupMember {
    label: String,
    program: Program,
    start_delay: Duration,
}

impl ProgramGroup {
    pub fn add(
        &mut self,
        name: Option<String>,
        program: Program,
        start_delay_seconds: Option<f64>,
    ) {
        let number = self.members.len() + 1;

        self.members.push(GroupMember {
            label: name.map_or_else(|| number.to_string(), |name| format!("{number} \"{name}\"")),
            program,
            start_delay: start_delay_seconds
                .filter(|seconds| seconds.is_finite() && *seconds > 0.0)
                .map_or(Duration::ZERO, Duration::from_secs_f64)
                .min(Program::MAX_TIMEOUT),
        });
    }

    pub fn format_world(&self, environment: &RuntimeEnvironment) -> String {
        self.members
            .first()
            .expect("a program group has members")
            .program
            .format_world(environment)
    }

    pub async fn run(
        self,
        source: &ServerRuntime,
        timeout: Duration,
    ) -> Result<String, LaunchFailure> {
        let mut runtimes = Vec::with_capacity(self.members.len());

        for member in &self.members {
            runtimes.push(member.program.start_runtime(source).await?);
        }

        let start = Instant::now();
        let tasks: Vec<_> = self
            .members
            .into_iter()
            .zip(runtimes)
            .map(|(member, runtime)| {
                let label = member.label;
                let task = tokio::task::spawn_local(async move {
                    tokio::time::sleep_until(start + member.start_delay).await;

                    runtime
                        .launch(&member.program.launch)
                        .finish(timeout.saturating_sub(member.start_delay))
                        .await
                });

                (label, task)
            })
            .collect();
        let mut text = String::new();

        for (label, task) in tasks {
            let outcome = task
                .await
                .unwrap_or_else(|_| Outcome::from_launch_failure(LaunchFailure::Unavailable));
            let summary = outcome
                .format_summary(timeout)
                .unwrap_or_else(|failure| LaunchFailureText(failure).to_string());

            let _ = write!(
                text,
                "{}Program {label}: {summary}{}\nTerminal:\n{}",
                if text.is_empty() { "" } else { "\n\n" },
                outcome
                    .window
                    .as_ref()
                    .map(|report| format!("\n{}", report.text()))
                    .unwrap_or_default(),
                outcome.screen
            );
        }

        Ok(text)
    }
}
