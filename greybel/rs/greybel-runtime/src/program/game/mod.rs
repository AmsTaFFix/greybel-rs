mod debugger;
mod files;
mod gui;
mod inspection;
mod keys;
mod profile;

use std::pin::pin;
use std::rc::Rc;
use std::time::Duration;

use files::{GameFile, GameSourceTable};
use futures_util::future::{self, Either, select};
use greybel_bundler::{PackBundle, PackOverlay};
use greybel_deploy::{DeployFailure, DeployPlan, Deployer, HookTarget};
use greybel_documents::Uri;
use greybel_interpreter::ProfileFlags;
use greybel_io::{Echo, GameFrame, GuiEvent, Io, Key, PrintOptions, TerminalUpdate};
use greyhack_message_hook_client::protocol::greyhack::{
    ContextProfileRpc, TerminalFrameRpc, TerminalImageRpc,
};
use greyhack_message_hook_client::protocol::{PLUGIN_VERSION, PROFILE_CAPABILITY_VERSION};
use greyhack_message_hook_client::{
    Breakpoint, CaptureOptions, Client, ClientOptions, Context, ContextOptions,
    GreybelNotification, HookConnection, LineProfileEntry, Payload, ProfileEntry,
};
use gui::GameGui;
use inspection::GameInspection;
use keys::{GameKey as _, PollKeyRelay};
use profile::GameProfile;
use typedef_core::Bytes;

use super::binary::{self, BinaryTarget};
use crate::protocol::{
    Exit, GameCaptureFailure, GameImage, GameWindowCover, HookVersionNotice, Launch, LaunchFailure,
    LogMessage, ProfileReport, SourceLocation, StopReason,
};
use crate::runtime::{CommandQueue, Host, RuntimeState};
use crate::uri::EditorUri as _;

/// How long a stopped run waits for the hook's report of its end.
const DISPOSAL_TIME: Duration = Duration::from_secs(5);

pub(crate) struct GameProgram<'r, H: Host> {
    state: &'r Rc<RuntimeState<H>>,
    commands: &'r mut CommandQueue,
    launch: &'r Launch<'static>,
    provider: PackOverlay<H::Provider>,
    io: Io,
    inspection: Option<GameInspection>,
    has_function_profile: bool,
    profile: Option<GameProfile>,
    sources: GameSourceTable,
    error: Option<(String, SourceLocation)>,
    start_time: Duration,
    has_end_report: bool,
    cover_time: Option<Duration>,
    key_relay: PollKeyRelay,
}

impl<'r, H: Host> GameProgram<'r, H> {
    pub(crate) async fn run(
        state: &'r Rc<RuntimeState<H>>,
        commands: &'r mut CommandQueue,
        launch: &'r Launch<'static>,
        port: u16,
        program_name: &str,
    ) -> Result<Exit, LaunchFailure> {
        let connection = HookConnection::open(ClientOptions::with_port(port))
            .await
            .map_err(|error| LaunchFailure::create_unreachable(error.to_string()))?;
        let mut program = Self {
            state,
            commands,
            launch,
            provider: PackOverlay::new(state.provider(launch), &PackBundle::default()),
            io: state.host.io(launch.key_release_delay()),
            inspection: None,
            has_function_profile: false,
            profile: None,
            sources: GameSourceTable::default(),
            error: None,
            start_time: Duration::ZERO,
            has_end_report: false,
            cover_time: None,
            key_relay: PollKeyRelay::new(launch.has_terminal_extension()),
        };

        program.io.stdout.use_game_frames();

        let outcome = program.start(&connection, program_name).await;

        if launch.debug {
            // Report counts before the launch response.
            state.report_breakpoints();
        }

        connection.shutdown().await;

        outcome
    }

    async fn start(
        &mut self,
        connection: &HookConnection,
        program_name: &str,
    ) -> Result<Exit, LaunchFailure> {
        let (client, status) = (connection.client(), connection.status());

        if let Some(version) = connection.version_mismatch() {
            self.state.host.report_hook_version(&HookVersionNotice {
                version: version.to_owned().into(),
                target_version: PLUGIN_VERSION.into(),
            });
        }

        if !status.has_player_client {
            return Err(LaunchFailure::create_unreachable(
                "Grey Hack has no active game; start a single-player game to run programs in it.",
            ));
        }

        if !status.is_single_player {
            return Err(LaunchFailure::create_invalid(
                "Running programs in Grey Hack needs a single-player game: in multiplayer the programs run on a \
                 server the player doesn't control, so Greybel can't start or debug them there. Building and \
                 importing work in multiplayer; run the program in the simulator or start a single-player game.",
            ));
        }

        self.prepare_profile(client).await;
        self.prepare_capture(client).await;

        self.write_assets(client).await?;

        let options = self.create_context_options(program_name).await?;
        let context = client.create_context(options).await.map_err(|error| {
            LaunchFailure::create_unreachable(format!(
                "Grey Hack didn't start the program: {error}"
            ))
        })?;

        self.state.host.report_program_start();
        self.start_time = self.state.host.clock().now();

        if let Some(capture) = self.launch.game_capture.as_ref()
            && self.capture_error().is_none()
        {
            match context
                .configure_frames(capture.width, capture.height, capture.frames)
                .await
            {
                // Configuration captures the pre-output terminal, so only its error is stored.
                Ok(image) if !image.error_message.is_empty() => {
                    self.store_capture_error(image.error_message.to_string());
                }
                Ok(_) => {}
                Err(error) => self.store_capture_error(format!(
                    "Grey Hack could not configure terminal images: {error}"
                )),
            }
        }

        if self.launch.debug && self.launch.stop_on_entry {
            self.state.stop_reason.set(Some(StopReason::Entry));

            let _ = context.set_debug_mode(true).await;
        }

        let exit = self.handle(&context).await;

        // Output after the hook's last game frame report, such as prints that arrived after the context ended.
        self.io.stdout.end_update(TerminalUpdate::default());

        if matches!(exit, Exit::Termination) && !self.has_end_report {
            self.capture_final_image(&context).await;

            if let Ok(covered_microseconds) = context.stop(DISPOSAL_TIME).await {
                self.record_end(covered_microseconds);
            }
        } else {
            let _ = context.dispose().await;
        }

        self.report_window_cover();

        Ok(exit)
    }

    fn record_end(&mut self, cover_microseconds: Option<i64>) {
        self.has_end_report = true;
        self.cover_time =
            cover_microseconds.map(|time| Duration::from_micros(u64::try_from(time).unwrap_or(0)));
    }

    fn report_window_cover(&self) {
        if let Some(cover_time) = self.cover_time {
            let run_time = self
                .state
                .host
                .clock()
                .now()
                .saturating_sub(self.start_time);

            self.state
                .host
                .report_game_window_cover(&GameWindowCover::new(cover_time, run_time));
        }
    }

    async fn prepare_profile(&mut self, client: &Client) {
        if !ProfileFlags::from_bits(self.launch.profile.unwrap_or(0))
            .contains(ProfileFlags::FUNCTIONS)
        {
            return;
        }

        self.has_function_profile = match client.profile_capability().await {
            Ok(capability) => capability.version >= PROFILE_CAPABILITY_VERSION,
            Err(_) => false,
        };

        if !self.has_function_profile {
            self.report_message(format!(
                "In-game profiling needs message hook profile support version {PROFILE_CAPABILITY_VERSION}; update it. The program will run without a profile."
            ));
        }
    }

    fn report_message(&self, text: String) {
        self.state.host.report_log(&LogMessage {
            text: text.into(),
            location: None,
            pack_module: None,
        });
    }

    async fn prepare_capture(&self, client: &Client) {
        if self.launch.game_capture.is_none() {
            return;
        }

        let failure = match client.terminal_image_capability().await {
            Ok(capability) if !capability.graphics_available => {
                Some("Grey Hack runs without a graphics device.".to_owned())
            }
            Ok(_) => None,
            Err(error) => Some(format!(
                "The message hook didn't report its terminal image support: {error}"
            )),
        };

        if let Some(message) = failure {
            self.store_capture_error(message);
        }
    }

    fn capture_error(&self) -> Option<String> {
        match &*self.state.game_image.borrow() {
            Some(Err(message)) => Some(message.clone()),
            _ => None,
        }
    }

    fn store_capture_error(&self, message: String) {
        self.store_result(Err(message));
    }

    fn store_image(&self, image: &TerminalImageRpc<'_>) -> Result<Vec<u8>, String> {
        let result = if image.error_message.is_empty() {
            Ok(image.png.0.clone())
        } else {
            Err(image.error_message.to_string())
        };

        self.store_result(result.clone());

        result
    }

    fn store_result(&self, result: Result<Vec<u8>, String>) {
        let mut image = self.state.game_image.borrow_mut();

        if result.is_err() && matches!(*image, Some(Ok(_))) {
            // A late capture error does not replace the final image.
            return;
        }

        *image = Some(result);
    }

    async fn capture_game_terminal(
        &self,
        context: &Context,
        width: u32,
        height: u32,
    ) -> Result<GameImage, GameCaptureFailure> {
        if let Some(message) = self.capture_error() {
            return Err(GameCaptureFailure::Unavailable { message });
        }

        let result = match context.capture_terminal(width, height).await {
            Ok(image) => self.store_image(&image),
            Err(error) => Err(format!("Grey Hack terminal capture failed: {error}")),
        };

        result
            .map(|png| GameImage { png: Bytes(png) })
            .map_err(|message| {
                self.store_capture_error(message.clone());

                GameCaptureFailure::Unavailable { message }
            })
    }

    /// The hook publishes a final image only for a program that ends by itself; a stopped program's terminal is
    /// captured before the stop ends it.
    async fn capture_final_image(&self, context: &Context) {
        if let Some(capture) = self.launch.game_capture.as_ref() {
            let _ = self
                .capture_game_terminal(context, capture.width, capture.height)
                .await;
        }
    }

    async fn write_assets(&mut self, client: &Client) -> Result<(), LaunchFailure> {
        let collection = self.launch.collect_assets(&self.provider).await?;

        collection.add_modules(&mut self.provider);

        for message in collection.create_difference_messages() {
            self.state.host.report_log(&message);
        }

        let Some(assets) = collection.bundle else {
            return Ok(());
        };

        if assets.files.is_empty() {
            return Ok(());
        }

        let launch = self.launch;
        let parse = |uri: &str| Uri::parse(&uri.to_canonical()).ok();
        let plan = DeployPlan {
            assets: Some(assets.clone()),
            ..DeployPlan::default()
        }
        .with_title(
            launch.root.as_deref().and_then(parse).as_ref(),
            parse(&launch.entry).as_ref(),
        );
        let report = Deployer::deploy(plan, &HookTarget::new(client), |_| {})
            .await
            .map_err(|failure| match failure {
                DeployFailure::Script { .. } => LaunchFailure::create_invalid(failure.to_string()),
                DeployFailure::Disconnect | DeployFailure::Connection { .. } => {
                    LaunchFailure::create_unreachable(failure.to_string())
                }
            })?;
        let summary = report.summarize_assets(&assets);

        self.report_message(summary);

        Ok(())
    }

    async fn create_context_options(
        &mut self,
        program_name: &str,
    ) -> Result<ContextOptions, LaunchFailure> {
        let launch = self.launch;
        let entry = Uri::parse(&launch.entry.to_canonical())
            .map_err(|error| LaunchFailure::create_invalid(error.to_string()))?;
        let binary = binary::build(launch, &self.provider, BinaryTarget::Game).await?;

        self.sources = GameSourceTable::new(&binary.source_map);

        if self.has_function_profile {
            self.profile = Some(
                GameProfile::new(
                    binary.source_map.clone(),
                    self.sources.clone(),
                    &self.provider,
                    launch,
                )
                .await,
            );
        }

        let binary = binary::name_sources(binary, GameFile::to_game_path);
        let filepath = entry.to_game_path();
        let basepath = match &launch.root {
            Some(root) => Uri::parse(&root.to_canonical())
                .map(|root| root.to_game_path())
                .unwrap_or_default(),
            None => filepath
                .rsplit_once('/')
                .map_or_else(String::new, |(folder, _)| folder.to_owned()),
        };

        Ok(ContextOptions {
            source: binary.code,
            source_map: binary.source_map,
            strict_mode: launch.strict_mode,
            params: launch.params.iter().map(ToString::to_string).collect(),
            filepath,
            basepath,
            program_name: program_name.to_owned(),
            debug_mode: launch.debug,
            breakpoints: self.breakpoints(),
            is_profile_enabled: self.has_function_profile,
            is_line_profile_enabled: ProfileFlags::from_bits(launch.profile.unwrap_or(0))
                .contains(ProfileFlags::LINES),
            capture: launch
                .game_capture
                .as_ref()
                .filter(|_| self.capture_error().is_none())
                .map(|capture| CaptureOptions {
                    width: capture.width,
                    height: capture.height,
                    is_frame_enabled: capture.frames,
                }),
            has_terminal_extension: launch.has_terminal_extension(),
        })
    }

    fn breakpoints(&self) -> Vec<Breakpoint> {
        let breakpoints = self.state.breakpoints.borrow();

        breakpoints
            .all_lines()
            .filter_map(|(uri, line)| {
                Some(Breakpoint {
                    filepath: Uri::parse(uri).ok()?.to_game_path(),
                    line_num: i32::try_from(line).unwrap_or(i32::MAX),
                })
            })
            .collect()
    }

    async fn handle(&mut self, context: &Context) -> Exit {
        let mut events = context.events();
        let clock = self.state.host.clock();
        let inbox = self.io.gui.inbox();
        let mut has_gui_events = true;
        // Outlives each event: a new sleep per event would never end while events arrive faster than the interval.
        let mut tick = clock.sleep(PollKeyRelay::INTERVAL);

        loop {
            let next = {
                let event = pin!(events.receive());
                let command = pin!(self.commands.recv());
                let gui_event = pin!(if has_gui_events {
                    Either::Left(inbox.next())
                } else {
                    Either::Right(future::pending())
                });

                match select(select(event, command), select(gui_event, &mut tick)).await {
                    Either::Left((Either::Left((event, _)), _)) => Either::Left(event),
                    Either::Left((Either::Right((command, _)), _)) => Either::Right(command),
                    Either::Right((Either::Left((gui_event, _)), _)) => {
                        match gui_event {
                            Some(gui_event) => Self::send_gui_event(context, gui_event).await,
                            None => has_gui_events = false,
                        }

                        continue;
                    }
                    Either::Right((Either::Right(_), _)) => {
                        self.key_relay.relay(&self.io.stdin, context).await;
                        tick = clock.sleep(PollKeyRelay::INTERVAL);

                        continue;
                    }
                }
            };
            let exit = match next {
                Either::Left(Some(event)) => self.handle_event(context, event).await,
                Either::Left(None) => Some(Exit::Crash {
                    message: match events.close_reason() {
                        Some(reason) => {
                            format!("The connection to Grey Hack's message hook ended: {reason}.")
                        }
                        None => "Grey Hack's message hook closed the connection.".to_owned(),
                    },
                    stack: Vec::new(),
                }),
                Either::Right(command) => self.handle_command(context, command).await,
            };

            if let Some(exit) = exit {
                return exit;
            }
        }
    }

    /// `AppLauncher` queues at most 16 events.
    async fn send_gui_event(context: &Context, event: GuiEvent) {
        let Ok(window) = i32::try_from(event.window) else {
            return;
        };

        let _ = context
            .send_gui_event(
                window,
                event.id.as_deref(),
                GameGui::convert_kind(event.kind),
                &event.values,
            )
            .await;
    }

    /// `ScriptWidget` applies the player's streaming modes to window text.
    fn apply_gui_ops(&self, context: &Context, zip_ops: &Bytes) {
        match GameGui::decode_ops(zip_ops) {
            Ok(ops) => self.io.gui.apply(
                ops,
                &GameGui::convert_streaming_modes(context.streaming_modes()),
            ),
            Err(error) => {
                self.report_message(format!(
                    "Grey Hack sent script window changes Greybel can't read: {error}"
                ));
            }
        }
    }

    fn end_game_frame(&self, frame: TerminalFrameRpc<'_>) {
        let png = frame.png;

        if let Some(png) = &png {
            self.state.game_image.replace(Some(Ok(png.0.clone())));
        }

        self.io.stdout.end_update(TerminalUpdate {
            game_frame: Some(GameFrame {
                time_microseconds: u64::try_from(frame.time_microseconds).unwrap_or(0),
                layout_microseconds: frame
                    .layout_microseconds
                    .and_then(|time| u64::try_from(time).ok()),
                character_count: frame
                    .character_count
                    .and_then(|count| u32::try_from(count).ok()),
                extension_microseconds: frame
                    .extension_microseconds
                    .and_then(|time| u64::try_from(time).ok()),
                command_character_count: frame
                    .command_character_count
                    .and_then(|count| u32::try_from(count).ok()),
                show_count: frame.show_count.and_then(|count| u32::try_from(count).ok()),
                png,
                capture_microseconds: frame
                    .capture_microseconds
                    .and_then(|time| u64::try_from(time).ok()),
            }),
            ..TerminalUpdate::default()
        });
    }

    fn report_profile(&self, report: &ContextProfileRpc<'_>) {
        let lines = report
            .lines
            .as_ref()
            .and_then(|lines| lines.decode_json::<Vec<LineProfileEntry>>())
            .unwrap_or_default();

        match report.entries.decode_json::<Vec<ProfileEntry>>() {
            Some(entries) => {
                if let Some(profile) = &self.profile {
                    self.state
                        .host
                        .report_profile(&ProfileReport::from(profile.create(entries, lines)));
                    self.report_message(
                        "In-game profile self time excludes Grey Hack's pauses between execution slices; total and wait include them."
                            .to_owned(),
                    );
                }
            }
            None => {
                self.report_message("Grey Hack returned an invalid in-game profile.".to_owned())
            }
        }
    }

    async fn handle_event(
        &mut self,
        context: &Context,
        event: GreybelNotification,
    ) -> Option<Exit> {
        match event {
            GreybelNotification::PrintSentClientRpc(print) => {
                if print.replace_text {
                    self.io.stdout.clear();
                }

                self.io
                    .stdout
                    .print(&print.zip_output.decode_text(), PrintOptions::default());
                // The output shows at once; the hook's report of the game frame that drew it ends the update.
                self.io.stdout.flush();
            }
            GreybelNotification::ClearScreenClientRpc(_) => self.io.stdout.clear(),
            GreybelNotification::GuiOpsClientRpc(ops) => self.apply_gui_ops(context, &ops.zip_ops),
            GreybelNotification::InputSentClientRpc(input) => {
                let prompt = input.zip_output.decode_text();
                let read = async {
                    if input.any_key {
                        self.io.stdin.read_key(&prompt).await.map(Key::to_game_name)
                    } else {
                        let echo = if input.is_password {
                            Echo::Masked
                        } else {
                            Echo::Visible
                        };

                        self.io.stdin.read_line(&prompt, echo).await
                    }
                };
                let read = pin!(read);
                let termination = pin!(self.commands.await_termination(|| {}));

                match select(read, termination).await {
                    Either::Left((line, _)) => {
                        let _ = context.send_input(&line.unwrap_or_default()).await;
                    }
                    Either::Right(_) => return Some(Exit::Termination),
                }
            }
            GreybelNotification::ContextBreakpointRpc(stop) => self.stop(context, &stop).await,
            GreybelNotification::TerminalImageRpc(image) => {
                let _ = self.store_image(&image);
            }
            GreybelNotification::TerminalFrameRpc(frame) => self.end_game_frame(frame),
            GreybelNotification::ContextWorkRpc(work) => self.io.stdout.report_work(
                Duration::from_micros(u64::try_from(work.work_microseconds).unwrap_or(0)),
            ),
            GreybelNotification::ContextProfileRpc(report) => self.report_profile(&report),
            GreybelNotification::ContextErrorRpc(error) => {
                self.error = Some((
                    error.message.into_owned(),
                    self.sources.locate(&error.filepath, error.line_num),
                ));
            }
            GreybelNotification::ContextCompletionRpc(outcome) => {
                self.record_end(outcome.covered_microseconds);

                return Some(if outcome.is_failed {
                    match self.error.take() {
                        Some((message, location)) => Exit::Crash {
                            message,
                            stack: if location.line == 0 {
                                Vec::new()
                            } else {
                                vec![location]
                            },
                        },
                        None => Exit::Crash {
                            message: "The program failed in Grey Hack.".to_owned(),
                            stack: Vec::new(),
                        },
                    }
                } else {
                    Exit::Completion
                });
            }
            GreybelNotification::ContextUnexpectedErrorRpc(error) => {
                return Some(Exit::Crash {
                    message: error.message.into_owned(),
                    stack: Vec::new(),
                });
            }
            GreybelNotification::TerminalKeyCaptureRpc(capture) => {
                self.key_relay.set_key_capture(capture.has_key_capture);
            }
            GreybelNotification::ContextDisposalRpc(disposal) => {
                self.record_end(disposal.covered_microseconds);

                return Some(Exit::Termination);
            }
            _ => {}
        }

        None
    }
}
