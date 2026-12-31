use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

use duplex_scheduler::{Clock, TokioScheduler};
use greybel_daemon_client::{LaunchError, ProgramLauncher};
use greybel_documents::{PathResolution, Uri};
use greybel_documents_fs_provider::FsProvider;
use greybel_io::{BufferedStdout, Io, Stdout, TextScreen};
use greybel_io_terminal::TerminalStdin;
use greybel_runtime::protocol::{
    Environment, GameWindowCover, HookVersionNotice, LogMessage, StopNotice,
};
use greybel_runtime_client::{RuntimeClient, RuntimeReport, RuntimeWorld};
use greyhack_terminal_text::LineSplitRule;
use greyhack_terminal_video::FrameFeed;
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};

use super::screen::RichTextScreen;
use super::window::CliWindowHost;
use crate::report::{self, HookVersionWarning};

pub struct TerminalRuntime {
    pub launcher: ProgramLauncher,
    pub world: RuntimeWorld,
    pub memory: Arc<BTreeMap<Uri, String>>,
    pub root: Uri,
    pub split_rule: LineSplitRule,
    pub capture: Option<Rc<RefCell<TextScreen>>>,
    pub feed: Option<FrameFeed>,
    pub is_extension_active: bool,
    pub windows: Rc<CliWindowHost>,
}

impl TerminalRuntime {
    pub async fn start(
        self,
        environment: &Environment,
    ) -> Result<(RuntimeClient, UnboundedReceiver<StopNotice>, Rc<Cell<bool>>), LaunchError> {
        let (stops, receiver) = mpsc::unbounded_channel();
        let clock: Rc<dyn Clock> = Rc::new(TokioScheduler::new());
        let has_game_frame = Rc::new(Cell::new(false));
        let screen = RichTextScreen::new(self.split_rule, self.capture)
            .with_feed(self.feed, &has_game_frame);

        screen.set_extension_active(self.is_extension_active);
        screen.set_failure_visible(matches!(environment, Environment::Mock { .. }));

        let stdout: Rc<dyn Stdout> = Rc::new(BufferedStdout::new(screen, clock));

        if matches!(environment, Environment::Game { .. }) {
            stdout.use_game_frames();
        }

        let stdin = Rc::new(TerminalStdin::new(Rc::clone(&stdout)));
        let documents =
            FsProvider::new(PathResolution::new(Vec::<String>::new()).with_folders([self.root]))
                .with_memory(self.memory);
        let seed = match environment {
            Environment::Mock { seed, .. } => Some(seed.as_ref()),
            Environment::Game { .. } => None,
        };
        let runtime = RuntimeClient::start(
            &self.launcher,
            &self.world,
            seed,
            Io {
                stdout,
                stdin,
                gui: self.windows,
            },
            documents,
            Rc::new(TerminalReport { stops }),
        )
        .await?;

        Ok((runtime, receiver, has_game_frame))
    }
}

struct TerminalReport {
    stops: UnboundedSender<StopNotice>,
}

impl RuntimeReport for TerminalReport {
    fn stop(&self, notice: StopNotice) {
        let _ = self.stops.send(notice);
    }

    fn log(&self, message: &LogMessage<'_>) {
        match &message.location {
            Some(location) => eprintln!(
                "{}: {}",
                report::SourcePlace::new(&location.uri, location.line, location.character),
                message.text
            ),
            None => eprintln!("{}", message.text),
        }
    }

    fn report_game_window_cover(&self, cover: &GameWindowCover) {
        if let Some(note) = cover.describe() {
            eprintln!("{note}");
        }
    }

    fn report_hook_version(&self, notice: &HookVersionNotice<'_>) {
        HookVersionWarning {
            version: &notice.version,
            target_version: &notice.target_version,
        }
        .report();
    }
}
