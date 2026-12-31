use std::io::{BufRead, IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::Args;
use clap::builder::PossibleValuesParser;
use greybel_daemon_server::DaemonAccess;
use greybel_doctor::{
    Area, CheckState, Doctor, DoctorError, DoctorOptions, DoctorReport, Fix, TaskPolicy,
};
use greybel_toolchain::ToolchainName;
use greyhack_setup::Platform;

use super::options::DaemonOptions;
use crate::report::Failure;

#[derive(Debug, Args)]
pub struct DoctorCommand {
    /// Applies the report's fixes after one confirmation, or only the fix `ID`, such as `install-hook`.
    #[arg(long, value_name = "ID", num_args = 0..=1, value_parser = PossibleValuesParser::new(Fix::IDS))]
    fix: Option<Option<String>>,
    /// Applies the fixes without confirmation.
    #[arg(long, short)]
    yes: bool,
    /// Prints the report as JSON; progress goes to standard error.
    #[arg(long)]
    json: bool,
    /// Grey Hack's folder [default: GREY_HACK_PATH, then your Steam libraries].
    #[arg(long, value_name = "FOLDER")]
    game: Option<PathBuf>,
    /// Port of this machine's daemon.
    #[arg(long, value_name = "PORT", env = "GREYBEL_DAEMON_PORT", default_value_t = DaemonAccess::DEFAULT_PORT)]
    daemon_port: u16,
}

impl DoctorCommand {
    pub fn run(self) -> ExitCode {
        match self.execute() {
            Ok(code) => code,
            Err(failure) => {
                failure.report();

                ExitCode::FAILURE
            }
        }
    }

    fn execute(&self) -> Result<ExitCode, Failure> {
        let doctor = Doctor::new(self.create_options()?);

        match &self.fix {
            None => {
                self.print(&doctor.check());

                Ok(ExitCode::SUCCESS)
            }
            Some(id) => self.apply(&doctor, id.as_deref()),
        }
    }

    fn create_options(&self) -> Result<DoctorOptions, Failure> {
        let platform = Platform::detect().map_err(|error| Failure::new("Doctor error", error))?;

        Ok(DoctorOptions {
            program_folder: Some(DaemonOptions::find_program_folder()?),
            game: self.game.clone(),
            daemon_port: self.daemon_port,
            ..DoctorOptions::new(Some(ToolchainName::current()), platform)
        })
    }

    fn apply(&self, doctor: &Doctor, id: Option<&str>) -> Result<ExitCode, Failure> {
        // After the update replaces greybel, Linux names the running program's file as deleted.
        let program =
            std::env::current_exe().map_err(|error| Failure::new("Doctor error", error))?;
        let report = doctor.check();
        let fixes: Vec<Fix> = match id {
            Some(id) => vec![report.find_fix(id).cloned().ok_or_else(|| {
                Failure::new(
                    "Doctor error",
                    format!(
                        "No check has the fix `{id}`; `greybel doctor` lists the report's fixes."
                    ),
                )
            })?],
            None => report.fixes().into_iter().cloned().collect(),
        };

        if fixes.is_empty() {
            self.print(&report);

            return Ok(ExitCode::SUCCESS);
        }

        self.confirm(&fixes)?;

        for fix in &fixes {
            self.apply_fix(doctor, fix)?;

            if matches!(fix, Fix::UpdateGreybel { .. }) {
                return self.restart(&program, id.is_none());
            }
        }

        self.print(&doctor.check());

        Ok(ExitCode::SUCCESS)
    }

    fn apply_fix(&self, doctor: &Doctor, fix: &Fix) -> Result<(), Failure> {
        let mut progress = |line: String| self.write_progress(&line);

        self.write_progress(&format!("{}.", fix.describe()));

        match doctor.apply(fix, TaskPolicy::Retain, &mut progress) {
            Err(DoctorError::DaemonBusy(message))
                if self.request_consent(&format!("{message} Stop them and update?")) =>
            {
                doctor.apply(fix, TaskPolicy::Stop, &mut progress)
            }
            result => result,
        }
        .map_err(|error| Failure::new("Doctor error", error))
    }

    /// Runs the new greybel for the remaining fixes, so they use its toolchain and message hook.
    fn restart(&self, program: &PathBuf, is_all: bool) -> Result<ExitCode, Failure> {
        let mut command = std::process::Command::new(program);

        command.arg("doctor");

        if is_all {
            command.arg("--fix");
        }

        if self.yes {
            command.arg("--yes");
        }

        if self.json {
            command.arg("--json");
        }

        if let Some(game) = &self.game {
            command.arg("--game").arg(game);
        }

        let status = command
            .arg("--daemon-port")
            .arg(self.daemon_port.to_string())
            .status()
            .map_err(|error| {
                Failure::new(
                    "Doctor error",
                    format!(
                        "greybel was updated, but {} couldn't start: {error}",
                        program.display()
                    ),
                )
            })?;

        Ok(status
            .code()
            .and_then(|code| u8::try_from(code).ok())
            .map_or(ExitCode::FAILURE, ExitCode::from))
    }

    fn confirm(&self, fixes: &[Fix]) -> Result<(), Failure> {
        if self.yes {
            return Ok(());
        }

        let question = fixes
            .iter()
            .fold("Apply these fixes?".to_owned(), |mut text, fix| {
                text.push_str("\n  - ");
                text.push_str(&fix.describe());

                text
            });

        if self.request_consent(&question) {
            Ok(())
        } else {
            Err(Failure::new(
                "Doctor error",
                "Nothing was changed. Pass --yes to apply the fixes without confirmation.",
            ))
        }
    }

    fn request_consent(&self, question: &str) -> bool {
        let stdin = std::io::stdin();

        if self.json || !stdin.is_terminal() {
            return false;
        }

        print!("{question} [y/N] ");

        let _ = std::io::stdout().flush();
        let mut response = String::new();
        let _ = stdin.lock().read_line(&mut response);

        response.trim().eq_ignore_ascii_case("y")
    }

    fn write_progress(&self, line: &str) {
        if self.json {
            eprintln!("{line}");
        } else {
            println!("{line}");
        }
    }

    fn print(&self, report: &DoctorReport) {
        if self.json {
            println!("{}", report.to_json());
        } else {
            println!("{}", ReportText(report));
        }
    }
}

struct ReportText<'a>(&'a DoctorReport);

impl std::fmt::Display for ReportText<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let report = self.0;
        let mut area: Option<Area> = None;

        for check in &report.checks {
            if area != Some(check.area) {
                if area.is_some() {
                    writeln!(formatter)?;
                }

                writeln!(formatter, "{}", check.area.title())?;
                area = Some(check.area);
            }

            writeln!(
                formatter,
                "  {:<8} {}: {}",
                check.state.name(),
                check.title,
                check.detail
            )?;

            if let Some(fix) = &check.fix {
                writeln!(
                    formatter,
                    "  {:<8} Fix: greybel doctor --fix {}",
                    "",
                    fix.id()
                )?;
            }

            if let Some(manual) = &check.manual {
                writeln!(formatter, "  {:<8} To do: {manual}", "")?;
            }
        }

        let problems = report.count(CheckState::Problem);
        let warnings = report.count(CheckState::Warning);
        let fixes = report.fixes().len();

        writeln!(formatter)?;

        if problems == 0 && warnings == 0 {
            return write!(formatter, "No problems found.");
        }

        write!(
            formatter,
            "{} and {}.",
            Self::count(problems, "problem"),
            Self::count(warnings, "warning")
        )?;

        if fixes > 0 {
            write!(
                formatter,
                " `greybel doctor --fix` applies the report's {}.",
                Self::count(fixes, "fix")
            )?;
        }

        Ok(())
    }
}

impl ReportText<'_> {
    fn count(count: usize, noun: &str) -> String {
        match (count, noun) {
            (1, noun) => format!("1 {noun}"),
            (count, "fix") => format!("{count} fixes"),
            (count, noun) => format!("{count} {noun}s"),
        }
    }
}
