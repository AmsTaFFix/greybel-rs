use std::io::IsTerminal as _;
use std::path::PathBuf;
use std::rc::Rc;

use clap::{Args, ValueEnum};
use greybel_project::LaunchTarget;
use greyhack_script_window::WindowSchedule;

use crate::report::Failure;
use crate::terminal::{CliWindowHost, WindowMode};

/// How Grey Hack's script windows (`create_window`) show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum GuiMode {
    /// A page in the system browser, served from 127.0.0.1 under a random token.
    Browser,
    /// The window's state on stderr at each show and close; the window takes no events.
    Off,
}

#[derive(Debug, Clone, Args)]
pub struct GuiModeOptions {
    /// How script windows show [default: browser when stderr is a terminal, else off].
    #[arg(long, value_enum)]
    pub gui: Option<GuiMode>,
}

#[derive(Debug, Clone, Args)]
pub struct GuiOptions {
    #[command(flatten)]
    pub mode: GuiModeOptions,
    /// Play a JSON list of window events, as MCP's `window_events`: `set`, `click`, `change`, `submit` or `close`,
    /// with `at_seconds` after the window shows or `at_wait` before the program's n-th read of its events. Implies
    /// `--gui off`.
    #[arg(long, value_name = "FILE")]
    pub gui_events: Option<PathBuf>,
    /// Save the program's last script window at the end of the run as a PNG, drawn as Grey Hack draws it.
    #[arg(long, value_name = "FILE")]
    pub window_screenshot: Option<PathBuf>,
}

impl GuiModeOptions {
    fn resolve(&self, has_events: bool) -> WindowMode {
        match self.gui {
            Some(GuiMode::Browser) => WindowMode::Browser,
            Some(GuiMode::Off) => WindowMode::Off,
            None if !has_events && std::io::stderr().is_terminal() => WindowMode::Browser,
            None => WindowMode::Off,
        }
    }

    pub fn create_windows(&self) -> Rc<CliWindowHost> {
        CliWindowHost::new(self.resolve(false), None)
    }
}

impl GuiOptions {
    pub fn create_windows(
        &self,
        target: LaunchTarget,
    ) -> Result<(Rc<CliWindowHost>, bool), Failure> {
        let schedule = self.read_schedule()?;

        if schedule.is_some() && self.mode.gui == Some(GuiMode::Browser) {
            return Err(Failure::from_input(
                "--gui-events plays the window's events itself; use it with --gui off.",
            ));
        }

        let has_reads = schedule.as_ref().is_some_and(WindowSchedule::has_reads);

        if has_reads && matches!(target, LaunchTarget::Game { .. }) {
            return Err(Failure::from_input(
                "`at_wait` counts the simulator's reads of window events; Grey Hack's aren't counted, so time \
                 in-game events with `at_seconds`.",
            ));
        }

        let mode = self.mode.resolve(schedule.is_some());

        Ok((CliWindowHost::new(mode, schedule), has_reads))
    }

    fn read_schedule(&self) -> Result<Option<WindowSchedule>, Failure> {
        let Some(file) = &self.gui_events else {
            return Ok(None);
        };
        let json = std::fs::read_to_string(file).map_err(|error| {
            Failure::from_input(format!("Can't read {}: {error}", file.display()))
        })?;

        WindowSchedule::from_json(&json)
            .map(Some)
            .map_err(|error| Failure::from_input(format!("{}: {error}.", file.display())))
    }

    pub fn write_screenshot(&self, windows: &CliWindowHost) -> Result<(), Failure> {
        let Some(file) = &self.window_screenshot else {
            return Ok(());
        };

        windows.write_screenshot(file).map(drop).map_err(|error| {
            Failure::new(
                "Window screenshot failed",
                format!("Can't write {}: {error}", file.display()),
            )
        })
    }
}
