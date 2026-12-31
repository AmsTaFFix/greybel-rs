use crate::failure::{DeployFailure, DeploySubject};
use crate::line::DeployLine;
use crate::plan::DeployPlan;
use crate::report::DeployReport;
use crate::schema::Progress;
use crate::script::DeployScript;
use crate::session::DeploySession;
use crate::target::{DeployInput, DeployTarget};

pub struct Deployer;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeployStep {
    pub progress: Progress,
    pub write_count: u32,
    /// Zero until the script reports its plan.
    pub write_total: u32,
}

impl Deployer {
    pub async fn deploy<T: DeployTarget>(
        plan: DeployPlan,
        target: &T,
        mut on_progress: impl FnMut(DeployStep),
    ) -> Result<DeployReport, DeployFailure> {
        let subject = DeploySubject {
            target: T::DISPLAY_NAME,
            asset_folder: plan.asset_folder().map(str::to_owned),
        };
        let title = plan.title.clone();
        let session = DeploySession::new(plan);
        let arguments = session.arguments();
        let input = DeployInput::new(session);
        let mut write_count = 0;
        let mut write_total = 0;
        let mut progress_failure = None;
        let message = target
            .run(
                DeployScript::CODE,
                &arguments,
                title.as_deref(),
                &input,
                |line| {
                    for progress in DeployLine::read::<Progress>(line).unwrap_or_default() {
                        match &progress {
                            Progress::Plan {
                                write_count: total, ..
                            } => write_total = *total,
                            Progress::Write { .. } => write_count += 1,
                            Progress::Failure { command, reason } => {
                                progress_failure = Some(format!("{command} failed: {reason}"));
                            }
                            _ => {}
                        }

                        on_progress(DeployStep {
                            progress,
                            write_count,
                            write_total,
                        });
                    }
                },
            )
            .await
            .map_err(|failure| DeployFailure::from_target(failure, subject.clone()))?;

        // A script that ends before its first prompt reports why only in its progress.
        input
            .finish(message.or(progress_failure))
            .map_err(|message| DeployFailure::Script { subject, message })
    }
}
