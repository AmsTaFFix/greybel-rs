use std::fmt::Write as _;

use greybel_documents_fs_provider::FsProvider;
use greybel_project::LaunchTarget;
use greyhack_terminal_text::LineSplitRule;
use greyhack_terminal_video::{FrameRenderer, StreamServer};
use rmcp::{Peer, RoleServer};

use super::SessionError;
use super::command::SessionKind;
use super::program::ProgramSession;
use super::request::SessionStartRequest;
use super::table::SessionInfo;
use super::user_prompt::UserPrompt;
use crate::server::program::{Program, ProgramRuntime, ServerRuntime, TerminalInspection};
use crate::server::request::{BreakpointRequest, KeyInput, RequestProject, SourceDocument};

pub(super) struct SessionStart<'a> {
    pub(super) kind: SessionKind,
    pub(super) source: SourceDocument,
    pub(super) request: &'a SessionStartRequest,
    pub(super) group: Option<String>,
}

impl SessionStart<'_> {
    async fn start_stream(
        request: &SessionStartRequest,
        split_rule: LineSplitRule,
        program_runtime: &ProgramRuntime,
    ) -> Result<Option<StreamServer>, SessionError> {
        if !request.stream && request.stream_port.is_none() {
            return Ok(None);
        }

        let renderer = FrameRenderer::new(
            split_rule,
            f32::from(TerminalInspection::DEFAULT_WIDTH),
            f32::from(TerminalInspection::DEFAULT_HEIGHT),
        );
        let (server, feed) = StreamServer::start(renderer, request.stream_port.unwrap_or(0))
            .await
            .map_err(|error| SessionError::Stream {
                message: error.to_string(),
            })?;

        program_runtime.attach_frame_feed(feed);

        Ok(Some(server))
    }

    pub(super) async fn launch(
        self,
        runtime: &ServerRuntime,
        place: LaunchTarget,
        peer: &Peer<RoleServer>,
    ) -> Result<(ProgramSession, SessionInfo, String), SessionError> {
        let request = self.request;
        let (entry, mut memory) = self.source.into_documents();

        if self.kind == SessionKind::Repl {
            let code = memory
                .get(&entry)
                .cloned()
                .or_else(|| FsProvider::text(&entry))
                .unwrap_or_default();

            memory.insert(entry.clone(), format!("{code}\ndebugger"));
        }

        let mut project = RequestProject::open(&entry, request.profile.as_deref())?;

        project.set_run(request.seed.clone(), request.params.clone());
        project.set_features(request.features.clone());

        let breakpoints = BreakpointRequest::group_by_file(request.breakpoints.clone(), &entry)?;
        let keys = KeyInput::parse_key_presses(&request.keys, place, request.keys_from.clone())?;
        let program = Program::new(
            &project,
            (entry.clone(), memory),
            place,
            request.variables.clone(),
            request.input.clone(),
            self.kind != SessionKind::Run,
        )
        .with_keys(keys)
        .with_window_events(&request.window_events, &request.window_events_from)?
        .with_interactive_input()
        .with_frame_log()
        .with_game_capture(
            u32::from(TerminalInspection::DEFAULT_WIDTH),
            u32::from(TerminalInspection::DEFAULT_HEIGHT),
            request.stream || request.stream_port.is_some(),
        );
        let program = if self.kind == SessionKind::Run {
            program.with_pause_control()
        } else {
            program
        };
        let split_rule = program.split_rule;
        let program_runtime = program
            .start_runtime(runtime)
            .await
            .map_err(|failure| SessionError::Launch { failure })?;
        let stream = Self::start_stream(request, split_rule, &program_runtime).await?;
        let mut notes = program.format_world(runtime);
        let breakpoint_notes =
            ProgramSession::apply_breakpoints(program_runtime.runtime(), &breakpoints).await;

        if !breakpoint_notes.is_empty() {
            let _ = write!(notes, "\n{breakpoint_notes}");
        }

        if program.launch.game_capture.is_some() && stream.is_some() {
            let _ = writeln!(
                notes,
                "Terminal stream uses frames drawn by Grey Hack when available."
            );
        }

        if let Some(server) = &stream {
            let url = server.url();
            let _ = writeln!(
                notes,
                "{} streams at {url}: Motion JPEG at {url}stream.mjpeg, YUV4MPEG2 at {url}stream.y4m, the latest \
                 frame at {url}frame.png.",
                FsProvider::display_path(&entry)
            );
        }

        let program_run = program_runtime.launch(&program.launch);
        let info = SessionInfo {
            kind: self.kind,
            group: self.group,
            program: FsProvider::display_path(&entry),
        };
        let session = ProgramSession::new(
            self.kind,
            entry,
            program_run,
            breakpoints.keys().cloned().collect(),
            split_rule,
            request.resolve_watch(self.kind),
            request.prompt_user.then(|| UserPrompt::new(peer.clone())),
        );
        let session = match stream {
            Some(server) => session.with_stream(server),
            None => session,
        };

        Ok((session, info, notes))
    }
}
