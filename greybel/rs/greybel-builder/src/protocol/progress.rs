use std::fmt;

#[cfg(feature = "game")]
use greybel_deploy::{DeployStep, Progress};

use super::{DeployProgress, DeployReport, DeployStage};

#[cfg(feature = "game")]
impl DeployProgress<'static> {
    pub(crate) fn from_step(step: DeployStep) -> Option<Self> {
        let progress = |stage, path: Option<String>| Self {
            stage,
            count: 0,
            total: 0,
            path: path.map(Into::into),
            message: None,
            report: None,
        };

        Some(match step.progress {
            Progress::Plan { .. } | Progress::Comparison { .. } => return None,
            Progress::Check {
                match_count,
                change_count,
            } => Self {
                count: match_count,
                total: match_count + change_count,
                ..progress(DeployStage::Check, None)
            },
            Progress::Deletion { path } => progress(DeployStage::Deletion, Some(path)),
            Progress::Write { path, .. } => Self {
                count: step.write_count,
                total: step.write_total.max(step.write_count),
                ..progress(DeployStage::Write, Some(path))
            },
            Progress::CompilationStart { entry } => {
                progress(DeployStage::CompilationStart, Some(entry))
            }
            Progress::CompilationEnd { binary } => {
                progress(DeployStage::CompilationEnd, Some(binary))
            }
            Progress::Failure { command, reason } => Self {
                message: Some(reason.into()),
                ..progress(DeployStage::Failure, Some(command))
            },
            Progress::Completion {
                write_count,
                match_count,
                delete_count,
                compile_count,
            } => Self {
                report: Some(DeployReport {
                    write_count,
                    match_count,
                    delete_count,
                    compile_count,
                }),
                ..progress(DeployStage::Completion, None)
            },
        })
    }
}

#[cfg(feature = "program")]
impl From<&greybel_deploy::DeployReport> for DeployReport {
    fn from(report: &greybel_deploy::DeployReport) -> Self {
        let count = |count: usize| u32::try_from(count).unwrap_or(u32::MAX);

        Self {
            write_count: report.write_count,
            match_count: report.match_count,
            delete_count: count(report.deletions.len()),
            compile_count: count(report.programs.len()),
        }
    }
}

impl fmt::Display for DeployProgress<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let path = self.path.as_deref().unwrap_or_default();

        match self.stage {
            DeployStage::Check => {
                return write!(
                    formatter,
                    "Checked the assets in Grey Hack: {} of {} unchanged",
                    self.count, self.total
                );
            }
            DeployStage::Deletion => return write!(formatter, "Deleted {path} in Grey Hack"),
            DeployStage::CompilationStart => {
                return write!(formatter, "Compiling {path} in Grey Hack");
            }
            DeployStage::CompilationEnd => {
                return write!(formatter, "Compiled {path} in Grey Hack");
            }
            DeployStage::Failure => {
                return write!(
                    formatter,
                    "The deploy script's {path} failed in Grey Hack: {}",
                    self.message.as_deref().unwrap_or_default()
                );
            }
            DeployStage::Completion => {
                formatter.write_str("Deployed into Grey Hack")?;

                if let Some(report) = &self.report {
                    write!(formatter, ": {report}")?;
                }

                return Ok(());
            }
            _ => {}
        }

        formatter.write_str(match self.stage {
            DeployStage::Upload => "Sending files to the message hook",
            DeployStage::Allocation => "Starting the deploy script in Grey Hack",
            DeployStage::PreScript => "Creating the folders in Grey Hack",
            DeployStage::FileCreation => "Creating files in Grey Hack",
            DeployStage::PostScript => "Compiling in Grey Hack",
            DeployStage::Cleanup => "Closing CodeEditor and Terminal in Grey Hack",
            _ => "Writing files in Grey Hack",
        })?;

        if self.total > 0 {
            write!(formatter, ": {} of {}", self.count, self.total)?;
        }

        if !path.is_empty() {
            write!(formatter, " ({path})")?;
        }

        Ok(())
    }
}

impl fmt::Display for DeployReport {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} written, {} unchanged, {} deleted, {} compiled",
            self.write_count, self.match_count, self.delete_count, self.compile_count
        )
    }
}
