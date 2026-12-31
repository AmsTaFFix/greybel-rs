use std::cell::Cell;
use std::fmt::Display;
use std::io::{IsTerminal as _, Write as _};

use clap::Args;
use greybel_builder::protocol::{BuildFailure, DeployProgress, DeployStage, HookVersionNotice};
use greybel_builder_client::DeployReport;
use greybel_documents::Uri;
use greybel_documents_fs_provider::FsProvider;
use greybel_runtime::protocol::{Exit, LaunchFailure};

#[derive(Debug, Clone, Copy, Args)]
pub struct Report {
    /// Suppress progress output and report failures only.
    #[arg(long)]
    silent: bool,
}

impl Report {
    pub fn print_progress(self, message: impl Display) {
        if !self.silent {
            println!("{message}");
        }
    }
}

pub struct DeployLog {
    report: Report,
    is_terminal: bool,
    stage: Cell<Option<DeployStage>>,
}

impl DeployLog {
    pub fn new(report: Report) -> Self {
        Self {
            report,
            is_terminal: std::io::stdout().is_terminal(),
            stage: Cell::new(None),
        }
    }
}

impl DeployReport for DeployLog {
    fn report_hook_version(&self, notice: &HookVersionNotice<'_>) {
        if self.is_terminal && self.stage.get().is_some() {
            print!("\r\x1b[2K");
        }

        HookVersionWarning {
            version: &notice.version,
            target_version: &notice.target_version,
        }
        .report();
    }

    fn report_progress(&self, progress: &DeployProgress<'_>) {
        if self.report.silent {
            return;
        }

        let is_new_stage = self.stage.replace(Some(progress.stage)) != Some(progress.stage);
        let is_persistent = matches!(
            progress.stage,
            DeployStage::Check
                | DeployStage::Deletion
                | DeployStage::CompilationEnd
                | DeployStage::Failure
                | DeployStage::Completion
        );

        if is_persistent {
            if self.is_terminal {
                print!("\r\x1b[2K");
            }

            println!("{progress}");
            self.stage.set(None);
        } else if self.is_terminal {
            print!("\r\x1b[2K{progress}");

            let _ = std::io::stdout().flush();
        } else if is_new_stage {
            println!("{progress}");
        }
    }
}

impl Drop for DeployLog {
    fn drop(&mut self) {
        if self.is_terminal && self.stage.get().is_some() {
            print!("\r\x1b[2K");

            let _ = std::io::stdout().flush();
        }
    }
}

pub struct HookVersionWarning<'a> {
    pub version: &'a str,
    pub target_version: &'a str,
}

impl HookVersionWarning<'_> {
    pub fn report(&self) {
        eprintln!(
            "Warning: Grey Hack's message hook is version {}, and this Greybel uses {}. Run `greybel game hook install` to update it.",
            self.version, self.target_version
        );
    }
}

#[derive(Debug)]
pub struct Failure {
    label: &'static str,
    message: String,
}

impl Failure {
    pub fn new(label: &'static str, message: impl Display) -> Self {
        Self {
            label,
            message: message.to_string(),
        }
    }

    pub fn from_input(message: impl Display) -> Self {
        Self::new("Invalid input", message)
    }

    pub fn build(failure: &BuildFailure) -> Self {
        let location = match failure {
            BuildFailure::Invalid {
                location: Some(location),
                ..
            } => Some(SourcePlace::new(
                &location.uri,
                location.line,
                location.character,
            )),
            _ => None,
        };

        Self::new("Build error", Self::format_with_place(failure, location))
    }

    pub fn from_launch_failure(failure: &LaunchFailure) -> Self {
        let (label, location) = match failure {
            LaunchFailure::Invalid { location, .. } => (
                "Prepare error",
                location.as_ref().map(|location| {
                    SourcePlace::new(&location.uri, location.line, location.character)
                }),
            ),
            LaunchFailure::Unreachable { .. } | LaunchFailure::Unavailable => {
                ("Grey Hack error", None)
            }
            LaunchFailure::Busy => ("Runtime error", None),
        };

        Self::new(label, Self::format_with_place(failure, location))
    }

    fn format_with_place(failure: impl Display, place: Option<SourcePlace<'_>>) -> String {
        match place {
            Some(place) => format!("{failure} at {place}"),
            None => failure.to_string(),
        }
    }

    pub fn report(&self) {
        eprintln!("{}: {}", self.label, self.message);
    }

    pub fn check_exit(exit: Result<Exit, LaunchFailure>) -> Result<(), Self> {
        match exit {
            Ok(Exit::Completion) => Ok(()),
            Ok(Exit::Crash { message, stack }) => {
                let mut text = message;

                for location in stack {
                    text.push_str("\n  at ");
                    text.push_str(
                        &SourcePlace::new(&location.uri, location.line, location.character)
                            .to_string(),
                    );
                }

                Err(Self::new("Runtime error", text))
            }
            Ok(Exit::Termination) => Err(Self::new(
                "Terminated",
                "The program was terminated before completion.",
            )),
            Err(failure) => Err(Self::from_launch_failure(&failure)),
        }
    }
}

pub struct SourcePlace<'a> {
    uri: &'a str,
    line: u32,
    character: u32,
}

impl<'a> SourcePlace<'a> {
    pub const fn new(uri: &'a str, line: u32, character: u32) -> Self {
        Self {
            uri,
            line,
            character,
        }
    }
}

impl Display for SourcePlace<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let path = Uri::parse(self.uri).map_or_else(
            |_| self.uri.to_owned(),
            |uri| FsProvider::display_path(&uri),
        );

        write!(formatter, "{path}:{}:{}", self.line, self.character)
    }
}
