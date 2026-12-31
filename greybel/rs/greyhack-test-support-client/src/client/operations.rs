use std::time::Duration;

use super::{GuildSetup, RequestKind, TestClient};
use crate::TestClientError;
use crate::protocol::test_support::{
    BlockchainReadyReply, CtfRatingReply, DebugReadyReply, ExecutionResultReply,
    ExploitPurchaseReply, ExploitsReply, FileStateReply, FileWriteReply, FixtureLibraryReply,
    FixtureNetworkReply, FixtureTarget, FixtureWeakness, GameEndReply, GuildsReply, HookStateReply,
    KernelReplacementReply, LibraryReleaseReply, LibraryReportReply, MemoryReply, MissionReply,
    NetworkConnectionReply, NetworkCreationReply, NetworkSnapshot, NetworkStateReply,
    PairExecutionResultReply, PlayerReadyReply, PlayerStateReply, PlayerTerminalReply, Reply,
    ScriptWindowImageReply, TracesReply, TrafficReadyReply, WindowImageReply, WordListsReply,
    ZeroDayRumorReply, ZeroDayStateReply,
};

impl TestClient {
    /// Greybel windows and panels lay out and finish their opening animations within this delay.
    const LAYOUT_DELAY_MS: u32 = 600;

    pub async fn setup_player(&self) -> Result<PlayerReadyReply, TestClientError> {
        match self.request(RequestKind::SetupPlayer).await? {
            Reply::PlayerReady(result) => Ok(result),
            _ => Err(TestClientError::UnexpectedResponse("PlayerReady")),
        }
    }

    pub async fn connect_network(
        &self,
        public_ip: &str,
    ) -> Result<NetworkConnectionReply, TestClientError> {
        match self
            .request(RequestKind::ConnectNetwork {
                public_ip: public_ip.to_owned(),
            })
            .await?
        {
            Reply::NetworkConnection(result) => Ok(result),
            _ => Err(TestClientError::UnexpectedResponse("NetworkConnection")),
        }
    }

    pub async fn write_file(
        &self,
        path: &str,
        content: &str,
    ) -> Result<FileWriteReply, TestClientError> {
        match self
            .request(RequestKind::WriteFile {
                path: path.to_owned(),
                content: content.to_owned(),
            })
            .await?
        {
            Reply::FileWrite(result) => Ok(result),
            _ => Err(TestClientError::UnexpectedResponse("FileWrite")),
        }
    }

    pub async fn create_network(
        &self,
        public_ip: &str,
    ) -> Result<NetworkCreationReply, TestClientError> {
        match self
            .request(RequestKind::CreateNetwork {
                public_ip: public_ip.to_owned(),
            })
            .await?
        {
            Reply::NetworkCreation(result) => Ok(result),
            _ => Err(TestClientError::UnexpectedResponse("NetworkCreation")),
        }
    }

    pub async fn create_fixture_network(
        &self,
        kind: &str,
        layout: &str,
        oldest_kernel: bool,
        targets: Vec<FixtureTarget>,
    ) -> Result<FixtureNetworkReply, TestClientError> {
        match self
            .request(RequestKind::CreateFixtureNetwork {
                kind: kind.to_owned(),
                layout: layout.to_owned(),
                oldest_kernel,
                targets,
            })
            .await?
        {
            Reply::FixtureNetwork(result) => Ok(result),
            _ => Err(TestClientError::UnexpectedResponse("FixtureNetwork")),
        }
    }

    pub async fn configure_computer(
        &self,
        local_ip: &str,
        fixture: &str,
    ) -> Result<(), TestClientError> {
        self.apply_fixture(RequestKind::ConfigureComputer {
            local_ip: local_ip.to_owned(),
            fixture: fixture.to_owned(),
        })
        .await
    }

    pub async fn setup_debug(&self) -> Result<DebugReadyReply, TestClientError> {
        match self.request(RequestKind::SetupDebug).await? {
            Reply::DebugReady(result) => Ok(result),
            _ => Err(TestClientError::UnexpectedResponse("DebugReady")),
        }
    }

    pub async fn setup_ctf(&self, event_name: &str) -> Result<(), TestClientError> {
        self.apply_fixture(RequestKind::SetupCtf {
            event_name: event_name.to_owned(),
        })
        .await
    }

    pub async fn rate_ctf(
        &self,
        event_name: &str,
        quality: i64,
        difficulty: i64,
    ) -> Result<CtfRatingReply, TestClientError> {
        match self
            .request(RequestKind::RateCtf {
                event_name: event_name.to_owned(),
                quality,
                difficulty,
            })
            .await?
        {
            Reply::CtfRating(result) => Ok(result),
            _ => Err(TestClientError::UnexpectedResponse("CtfRating")),
        }
    }

    pub async fn execute(
        &self,
        source: &str,
        filepath: &str,
        basepath: &str,
        program_name: &str,
    ) -> Result<ExecutionResultReply, TestClientError> {
        match self
            .request(RequestKind::Execute {
                source: source.to_owned(),
                filepath: filepath.to_owned(),
                basepath: basepath.to_owned(),
                program_name: program_name.to_owned(),
            })
            .await?
        {
            Reply::ExecutionResult(result) => Ok(result),
            _ => Err(TestClientError::UnexpectedResponse("ExecutionResult")),
        }
    }

    pub async fn capture_mirror(
        &self,
        source: &str,
        width: u32,
        height: u32,
        captures: u32,
    ) -> Result<ExecutionResultReply, TestClientError> {
        match self
            .request(RequestKind::CaptureMirror {
                source: source.to_owned(),
                width,
                height,
                captures,
            })
            .await?
        {
            Reply::ExecutionResult(result) => Ok(result),
            _ => Err(TestClientError::UnexpectedResponse("ExecutionResult")),
        }
    }

    pub async fn execute_in_terminal(
        &self,
        source: &str,
        filepath: &str,
        basepath: &str,
        program_name: &str,
        safe_terminal: bool,
    ) -> Result<ExecutionResultReply, TestClientError> {
        match self
            .request(RequestKind::ExecuteInTerminal {
                source: source.to_owned(),
                filepath: filepath.to_owned(),
                basepath: basepath.to_owned(),
                program_name: program_name.to_owned(),
                safe_terminal,
            })
            .await?
        {
            Reply::ExecutionResult(result) => Ok(result),
            _ => Err(TestClientError::UnexpectedResponse("ExecutionResult")),
        }
    }

    pub async fn run_in_player_terminal(
        &self,
        source: &str,
        program_name: &str,
    ) -> Result<PlayerTerminalReply, TestClientError> {
        match self
            .request(RequestKind::RunInPlayerTerminal {
                source: source.to_owned(),
                program_name: program_name.to_owned(),
            })
            .await?
        {
            Reply::PlayerTerminal(result) => Ok(result),
            _ => Err(TestClientError::UnexpectedResponse("PlayerTerminal")),
        }
    }

    pub async fn capture_player_terminal(
        &self,
        pid: i32,
        title: &str,
    ) -> Result<WindowImageReply, TestClientError> {
        match self
            .request(RequestKind::CapturePlayerTerminal {
                pid,
                title: title.to_owned(),
            })
            .await?
        {
            Reply::WindowImage(result) => Ok(result),
            _ => Err(TestClientError::UnexpectedResponse("WindowImage")),
        }
    }

    /// Empty `focus` selects no widget.
    pub async fn capture_script_window(
        &self,
        pid: i32,
        title: &str,
        focus: &str,
    ) -> Result<ScriptWindowImageReply, TestClientError> {
        match self
            .request(RequestKind::CaptureScriptWindow {
                pid,
                title: title.to_owned(),
                focus: focus.to_owned(),
            })
            .await?
        {
            Reply::ScriptWindowImage(result) => Ok(result),
            _ => Err(TestClientError::UnexpectedResponse("ScriptWindowImage")),
        }
    }

    pub async fn press_player_terminal_key(
        &self,
        pid: i32,
        key: &str,
    ) -> Result<(), TestClientError> {
        match self
            .request(RequestKind::PressPlayerTerminalKey {
                pid,
                key: key.to_owned(),
            })
            .await?
        {
            Reply::Application => Ok(()),
            _ => Err(TestClientError::UnexpectedResponse("Application")),
        }
    }

    pub async fn toggle_player_terminal_region(&self, pid: i32) -> Result<(), TestClientError> {
        match self
            .request(RequestKind::TogglePlayerTerminalRegion { pid })
            .await?
        {
            Reply::Application => Ok(()),
            _ => Err(TestClientError::UnexpectedResponse("Application")),
        }
    }

    pub async fn close_player_terminal(&self, pid: i32) -> Result<(), TestClientError> {
        match self
            .request(RequestKind::ClosePlayerTerminal { pid })
            .await?
        {
            Reply::Application => Ok(()),
            _ => Err(TestClientError::UnexpectedResponse("Application")),
        }
    }

    /// Blocks the game's main thread for `frame` in every frame until `Duration::ZERO` or the client's shutdown.
    pub async fn pace_frames(&self, frame: Duration) -> Result<(), TestClientError> {
        let frame_milliseconds = u32::try_from(frame.as_millis()).unwrap_or(u32::MAX);

        match self
            .request(RequestKind::PaceFrames { frame_milliseconds })
            .await?
        {
            Reply::Application => Ok(()),
            _ => Err(TestClientError::UnexpectedResponse("Application")),
        }
    }

    /// Makes the message hook report the game's window covered, as macOS does while other windows hide it, or follow
    /// macOS's report again with `false`; the client's shutdown also restores it.
    pub async fn cover_window(&self, is_covered: bool) -> Result<(), TestClientError> {
        match self
            .request(RequestKind::CoverWindow { is_covered })
            .await?
        {
            Reply::Application => Ok(()),
            _ => Err(TestClientError::UnexpectedResponse("Application")),
        }
    }

    pub async fn query_hook(&self) -> Result<HookStateReply, TestClientError> {
        self.request_hook_state(RequestKind::QueryHook).await
    }

    pub async fn open_hook_panel(&self) -> Result<HookStateReply, TestClientError> {
        self.request_hook_state(RequestKind::OpenHookPanel).await
    }

    pub async fn press_hook_panel_entry(
        &self,
        label: &str,
    ) -> Result<HookStateReply, TestClientError> {
        self.request_hook_state(RequestKind::PressHookPanelEntry {
            label: label.to_owned(),
        })
        .await
    }

    pub async fn press_hook_button(
        &self,
        window: &str,
        label: &str,
    ) -> Result<HookStateReply, TestClientError> {
        self.request_hook_state(RequestKind::PressHookButton {
            window: window.to_owned(),
            label: label.to_owned(),
        })
        .await
    }

    pub async fn capture_desktop(&self, area: &str) -> Result<WindowImageReply, TestClientError> {
        self.capture_desktop_after(area, Self::LAYOUT_DELAY_MS)
            .await
    }

    pub async fn capture_desktop_after(
        &self,
        area: &str,
        delay_ms: u32,
    ) -> Result<WindowImageReply, TestClientError> {
        match self
            .request(RequestKind::CaptureDesktop {
                area: area.to_owned(),
                delay: delay_ms,
            })
            .await?
        {
            Reply::WindowImage(result) => Ok(result),
            _ => Err(TestClientError::UnexpectedResponse("WindowImage")),
        }
    }

    /// Applies a built-in theme until the next player setup restores the previous theme.
    pub async fn apply_theme(&self, name: &str) -> Result<(), TestClientError> {
        self.apply_fixture(RequestKind::ApplyTheme {
            name: name.to_owned(),
        })
        .await
    }

    /// The game's memory after a full garbage collection.
    pub async fn query_memory(&self) -> Result<MemoryReply, TestClientError> {
        match self.request(RequestKind::QueryMemory).await? {
            Reply::Memory(result) => Ok(result),
            _ => Err(TestClientError::UnexpectedResponse("Memory")),
        }
    }

    async fn request_hook_state(
        &self,
        kind: RequestKind,
    ) -> Result<HookStateReply, TestClientError> {
        match self.request(kind).await? {
            Reply::HookState(result) => Ok(result),
            _ => Err(TestClientError::UnexpectedResponse("HookState")),
        }
    }

    pub async fn execute_interactive(
        &self,
        source: &str,
        filepath: &str,
        basepath: &str,
        program_name: &str,
        inputs: &[String],
    ) -> Result<ExecutionResultReply, TestClientError> {
        match self
            .request(RequestKind::ExecuteInteractive {
                source: source.to_owned(),
                filepath: filepath.to_owned(),
                basepath: basepath.to_owned(),
                program_name: program_name.to_owned(),
                inputs: inputs.to_vec(),
            })
            .await?
        {
            Reply::ExecutionResult(result) => Ok(result),
            _ => Err(TestClientError::UnexpectedResponse("ExecutionResult")),
        }
    }

    pub async fn execute_until_input(
        &self,
        source: &str,
        filepath: &str,
        basepath: &str,
        program_name: &str,
    ) -> Result<ExecutionStep, TestClientError> {
        self.request(RequestKind::ExecuteUntilInput {
            source: source.to_owned(),
            filepath: filepath.to_owned(),
            basepath: basepath.to_owned(),
            program_name: program_name.to_owned(),
        })
        .await
        .and_then(ExecutionStep::from_reply)
    }

    pub async fn type_input(&self, input: &str) -> Result<ExecutionStep, TestClientError> {
        self.request(RequestKind::TypeInput {
            input: input.to_owned(),
        })
        .await
        .and_then(ExecutionStep::from_reply)
    }

    pub async fn execute_pair(
        &self,
        first_source: &str,
        second_source: &str,
        filepath: &str,
        basepath: &str,
        program_name: &str,
    ) -> Result<PairExecutionResultReply, TestClientError> {
        match self
            .request(RequestKind::ExecutePair {
                first_source: first_source.to_owned(),
                second_source: second_source.to_owned(),
                filepath: filepath.to_owned(),
                basepath: basepath.to_owned(),
                program_name: program_name.to_owned(),
            })
            .await?
        {
            Reply::PairExecutionResult(result) => Ok(result),
            _ => Err(TestClientError::UnexpectedResponse("PairExecutionResult")),
        }
    }

    pub async fn player_state(&self) -> Result<PlayerStateReply, TestClientError> {
        match self.request(RequestKind::QueryPlayer).await? {
            Reply::PlayerState(result) => Ok(result),
            _ => Err(TestClientError::UnexpectedResponse("PlayerState")),
        }
    }

    pub async fn file_state(&self, path: &str) -> Result<FileStateReply, TestClientError> {
        match self
            .request(RequestKind::QueryFile {
                path: path.to_owned(),
            })
            .await?
        {
            Reply::FileState(result) => Ok(result),
            _ => Err(TestClientError::UnexpectedResponse("FileState")),
        }
    }

    pub async fn set_router_kernel_requirement(
        &self,
        local_ip: &str,
        requirement: u8,
    ) -> Result<KernelReplacementReply, TestClientError> {
        match self
            .request(RequestKind::SetRouterKernelRequirement {
                local_ip: local_ip.to_owned(),
                requirement,
            })
            .await?
        {
            Reply::KernelReplacement(result) => Ok(result),
            _ => Err(TestClientError::UnexpectedResponse("KernelReplacement")),
        }
    }

    pub async fn write_router_kernel(
        &self,
        local_ip: &str,
        content: &str,
    ) -> Result<(), TestClientError> {
        match self
            .request(RequestKind::WriteRouterKernel {
                local_ip: local_ip.to_owned(),
                content: content.to_owned(),
            })
            .await?
        {
            Reply::Application => Ok(()),
            _ => Err(TestClientError::UnexpectedResponse("Application")),
        }
    }

    pub async fn network_state(&self) -> Result<NetworkSnapshot, TestClientError> {
        match self.request(RequestKind::QueryNetwork).await? {
            Reply::NetworkState(NetworkStateReply { network }) => Ok(network),
            _ => Err(TestClientError::UnexpectedResponse("NetworkState")),
        }
    }

    pub async fn install_library(
        &self,
        local_ip: &str,
        name: &str,
        reward: u8,
    ) -> Result<(), TestClientError> {
        self.install_library_with(local_ip, name, &[reward]).await
    }

    pub async fn install_library_with(
        &self,
        local_ip: &str,
        name: &str,
        rewards: &[u8],
    ) -> Result<(), TestClientError> {
        match self
            .request(RequestKind::InstallLibrary {
                local_ip: local_ip.to_owned(),
                name: name.to_owned(),
                rewards: rewards.to_vec(),
            })
            .await?
        {
            Reply::Application => Ok(()),
            _ => Err(TestClientError::UnexpectedResponse("Application")),
        }
    }

    pub async fn install_fixture_library(
        &self,
        local_ip: &str,
        name: &str,
        weaknesses: Vec<FixtureWeakness>,
        register_exploits: bool,
    ) -> Result<FixtureLibraryReply, TestClientError> {
        match self
            .request(RequestKind::InstallFixtureLibrary {
                local_ip: local_ip.to_owned(),
                name: name.to_owned(),
                weaknesses,
                register_exploits,
            })
            .await?
        {
            Reply::FixtureLibrary(result) => Ok(result),
            _ => Err(TestClientError::UnexpectedResponse("FixtureLibrary")),
        }
    }

    pub async fn setup_blockchain(
        &self,
        coin_name: &str,
        wallet_user: &str,
    ) -> Result<BlockchainReadyReply, TestClientError> {
        match self
            .request(RequestKind::SetupBlockchain {
                coin_name: coin_name.to_owned(),
                wallet_user: wallet_user.to_owned(),
            })
            .await?
        {
            Reply::BlockchainReady(result) => Ok(result),
            _ => Err(TestClientError::UnexpectedResponse("BlockchainReady")),
        }
    }

    pub async fn setup_mail(&self, user: &str, password: &str) -> Result<(), TestClientError> {
        self.apply_fixture(RequestKind::SetupMail {
            user: user.to_owned(),
            password: password.to_owned(),
        })
        .await
    }

    pub async fn configure_economy(
        &self,
        fixture: &str,
        coin: &str,
        wallet: &str,
        subwallet: &str,
    ) -> Result<(), TestClientError> {
        self.apply_fixture(RequestKind::ConfigureEconomy {
            fixture: fixture.to_owned(),
            coin: coin.to_owned(),
            wallet: wallet.to_owned(),
            subwallet: subwallet.to_owned(),
        })
        .await
    }

    pub async fn setup_wallet(&self, user: &str, password: &str) -> Result<(), TestClientError> {
        self.apply_fixture(RequestKind::SetupWallet {
            user: user.to_owned(),
            password: password.to_owned(),
        })
        .await
    }

    pub async fn configure_mail(
        &self,
        fixture: &str,
        address: &str,
        sender: &str,
    ) -> Result<(), TestClientError> {
        self.apply_fixture(RequestKind::ConfigureMail {
            fixture: fixture.to_owned(),
            address: address.to_owned(),
            sender: sender.to_owned(),
        })
        .await
    }

    pub async fn delete_ctf(&self, event_name: &str) -> Result<(), TestClientError> {
        self.apply_fixture(RequestKind::DeleteCtf {
            event_name: event_name.to_owned(),
        })
        .await
    }

    pub async fn configure_appliance(
        &self,
        local_ip: &str,
        fixture: &str,
    ) -> Result<(), TestClientError> {
        self.apply_fixture(RequestKind::ConfigureAppliance {
            local_ip: local_ip.to_owned(),
            fixture: fixture.to_owned(),
        })
        .await
    }

    pub async fn setup_foreign_coin(
        &self,
        coin_name: &str,
        user: &str,
        password: &str,
    ) -> Result<(), TestClientError> {
        self.apply_fixture(RequestKind::SetupForeignCoin {
            coin_name: coin_name.to_owned(),
            user: user.to_owned(),
            password: password.to_owned(),
        })
        .await
    }

    pub async fn forward_rshell(&self, local_ip: &str) -> Result<(), TestClientError> {
        match self
            .request(RequestKind::ForwardService {
                local_ip: local_ip.to_owned(),
                public_port: 1222,
                internal_port: 1222,
                service: "rshell".to_owned(),
            })
            .await?
        {
            Reply::Application => Ok(()),
            _ => Err(TestClientError::UnexpectedResponse("Application")),
        }
    }

    pub async fn lock_appliance(&self, local_ip: &str) -> Result<(), TestClientError> {
        match self
            .request(RequestKind::LockAppliance {
                local_ip: local_ip.to_owned(),
            })
            .await?
        {
            Reply::Application => Ok(()),
            _ => Err(TestClientError::UnexpectedResponse("Application")),
        }
    }

    pub async fn prime_flood(&self, local_ip: &str) -> Result<(), TestClientError> {
        self.apply_fixture(RequestKind::PrimeFlood {
            local_ip: local_ip.to_owned(),
        })
        .await
    }

    pub async fn freeze_clock(&self) -> Result<(), TestClientError> {
        self.apply_fixture(RequestKind::FreezeClock).await
    }

    pub async fn disable_network(
        &self,
        public_ip: &str,
        is_disabled: bool,
    ) -> Result<(), TestClientError> {
        match self
            .request(RequestKind::DisableNetwork {
                public_ip: public_ip.to_owned(),
                is_disabled,
            })
            .await?
        {
            Reply::Application => Ok(()),
            _ => Err(TestClientError::UnexpectedResponse("Application")),
        }
    }

    pub async fn promote_admin(&self, public_ip: &str) -> Result<(), TestClientError> {
        self.apply_fixture(RequestKind::PromoteAdmin {
            public_ip: public_ip.to_owned(),
        })
        .await
    }

    pub async fn fire_npc(&self, public_ip: &str, user: &str) -> Result<(), TestClientError> {
        self.apply_fixture(RequestKind::FireNpc {
            public_ip: public_ip.to_owned(),
            user: user.to_owned(),
        })
        .await
    }

    pub async fn refresh_npc_account(
        &self,
        public_ip: &str,
        user: &str,
    ) -> Result<(), TestClientError> {
        self.apply_fixture(RequestKind::RefreshNpcAccount {
            public_ip: public_ip.to_owned(),
            user: user.to_owned(),
        })
        .await
    }

    pub async fn configure_zero_day_info(&self, public_ip: &str) -> Result<(), TestClientError> {
        self.apply_fixture(RequestKind::ConfigZeroDayInfo {
            public_ip: public_ip.to_owned(),
        })
        .await
    }

    pub async fn set_phone_alarm(
        &self,
        public_ip: &str,
        user: &str,
        hour: i64,
        minute: i64,
        delete_alarm: bool,
    ) -> Result<(), TestClientError> {
        self.apply_fixture(RequestKind::SetPhoneAlarm {
            public_ip: public_ip.to_owned(),
            user: user.to_owned(),
            hour,
            minute,
            delete_alarm,
        })
        .await
    }

    pub async fn setup_traffic(&self) -> Result<TrafficReadyReply, TestClientError> {
        match self.request(RequestKind::SetupTraffic).await? {
            Reply::TrafficReady(result) => Ok(result),
            _ => Err(TestClientError::UnexpectedResponse("TrafficReady")),
        }
    }

    pub async fn trigger_traffic_accident(
        &self,
        user: &str,
        public_ip: &str,
        police_ip: &str,
    ) -> Result<(), TestClientError> {
        self.apply_fixture(RequestKind::TrafficAccident {
            user: user.to_owned(),
            public_ip: public_ip.to_owned(),
            police_ip: police_ip.to_owned(),
        })
        .await
    }

    pub async fn reset_traffic_cooldown(&self) -> Result<(), TestClientError> {
        self.apply_fixture(RequestKind::ResetTrafficCooldown).await
    }

    pub async fn hire_rental_admin(&self, public_ip: &str) -> Result<(), TestClientError> {
        self.apply_fixture(RequestKind::HireRentalAdmin {
            public_ip: public_ip.to_owned(),
        })
        .await
    }

    pub async fn rent_network(
        &self,
        public_ip: &str,
        amount: i64,
        home: bool,
    ) -> Result<(), TestClientError> {
        self.apply_fixture(RequestKind::RentNetwork {
            public_ip: public_ip.to_owned(),
            amount,
            home,
        })
        .await
    }

    pub async fn serve_rental_admin(
        &self,
        public_ip: &str,
        hire: bool,
    ) -> Result<(), TestClientError> {
        self.apply_fixture(RequestKind::RentalAdminService {
            public_ip: public_ip.to_owned(),
            hire,
        })
        .await
    }

    pub async fn run_payments(&self) -> Result<(), TestClientError> {
        self.apply_fixture(RequestKind::RunPayments).await
    }

    pub async fn run_payment(&self, kind: &str) -> Result<(), TestClientError> {
        self.apply_fixture(RequestKind::RunPayment {
            kind: kind.to_owned(),
        })
        .await
    }

    pub async fn set_player_money(&self, money: f64) -> Result<(), TestClientError> {
        self.apply_fixture(RequestKind::SetPlayerMoney { money })
            .await
    }

    pub async fn force_admin_login(&self, public_ip: &str) -> Result<(), TestClientError> {
        self.apply_fixture(RequestKind::ForceAdminLogin {
            public_ip: public_ip.to_owned(),
        })
        .await
    }

    pub async fn advance_clock(&self, seconds: u64) -> Result<(), TestClientError> {
        self.apply_fixture(RequestKind::AdvanceClock { seconds })
            .await
    }

    pub async fn reboot_player(&self, safe_mode: bool) -> Result<(), TestClientError> {
        self.apply_fixture(RequestKind::RebootPlayer { safe_mode })
            .await
    }

    pub async fn disconnect_player(&self) -> Result<(), TestClientError> {
        self.apply_fixture(RequestKind::DisconnectPlayer).await
    }

    pub async fn spawn_network(&self, kind: &str) -> Result<NetworkCreationReply, TestClientError> {
        match self
            .request(RequestKind::SpawnNetwork {
                kind: kind.to_owned(),
            })
            .await?
        {
            Reply::NetworkCreation(result) => Ok(result),
            _ => Err(TestClientError::UnexpectedResponse("NetworkCreation")),
        }
    }

    pub async fn spawn_ctf_network(&self) -> Result<NetworkCreationReply, TestClientError> {
        match self.request(RequestKind::SpawnCtfNetwork).await? {
            Reply::NetworkCreation(result) => Ok(result),
            _ => Err(TestClientError::UnexpectedResponse("NetworkCreation")),
        }
    }

    pub async fn allow_firewall(&self, local_ip: &str) -> Result<(), TestClientError> {
        self.apply_fixture(RequestKind::AllowFirewall {
            local_ip: local_ip.to_owned(),
        })
        .await
    }

    pub async fn generate_mission(
        &self,
        kind: &str,
        index: u32,
    ) -> Result<MissionReply, TestClientError> {
        match self
            .request(RequestKind::Mission {
                kind: kind.to_owned(),
                index,
            })
            .await?
        {
            Reply::Mission(result) => Ok(result),
            _ => Err(TestClientError::UnexpectedResponse("Mission")),
        }
    }

    pub async fn run_zero_day_rumor(&self) -> Result<ZeroDayRumorReply, TestClientError> {
        match self.request(RequestKind::ZeroDayRumor).await? {
            Reply::ZeroDayRumor(result) => Ok(result),
            _ => Err(TestClientError::UnexpectedResponse("ZeroDayRumor")),
        }
    }

    pub async fn configure_zero_day_state(
        &self,
        player_id: &str,
        open: bool,
        fresh: bool,
        first_rumor: bool,
        bind_user: &str,
        bind_to: &str,
    ) -> Result<ZeroDayStateReply, TestClientError> {
        match self
            .request(RequestKind::ZeroDayState {
                player_id: player_id.to_owned(),
                open,
                fresh,
                first_rumor,
                bind_user: bind_user.to_owned(),
                bind_to: bind_to.to_owned(),
            })
            .await?
        {
            Reply::ZeroDayState(result) => Ok(result),
            _ => Err(TestClientError::UnexpectedResponse("ZeroDayState")),
        }
    }

    pub async fn create_zero_day_chain(&self) -> Result<MissionReply, TestClientError> {
        match self.request(RequestKind::CreateZeroDayChain).await? {
            Reply::Mission(result) => Ok(result),
            _ => Err(TestClientError::UnexpectedResponse("Mission")),
        }
    }

    pub async fn create_procedural_mission(&self) -> Result<MissionReply, TestClientError> {
        match self.request(RequestKind::CreateProceduralMission).await? {
            Reply::Mission(result) => Ok(result),
            _ => Err(TestClientError::UnexpectedResponse("Mission")),
        }
    }

    pub async fn unlock_debug_library(
        &self,
        public_ip: &str,
        lan_ip: &str,
        path: &str,
    ) -> Result<bool, TestClientError> {
        match self
            .request(RequestKind::UnlockDebugLibrary {
                public_ip: public_ip.to_owned(),
                lan_ip: lan_ip.to_owned(),
                path: path.to_owned(),
            })
            .await?
        {
            Reply::ZeroDayUnlock(result) => Ok(result),
            _ => Err(TestClientError::UnexpectedResponse("ZeroDayUnlock")),
        }
    }

    pub async fn query_exploits(
        &self,
        library: &str,
        version: &str,
    ) -> Result<ExploitsReply, TestClientError> {
        match self
            .request(RequestKind::QueryExploits {
                library: library.to_owned(),
                version: version.to_owned(),
            })
            .await?
        {
            Reply::Exploits(result) => Ok(result),
            _ => Err(TestClientError::UnexpectedResponse("Exploits")),
        }
    }

    pub async fn buy_exploit(
        &self,
        library: &str,
        version: &str,
        exploit: &str,
        folder: &str,
        compile: bool,
    ) -> Result<ExploitPurchaseReply, TestClientError> {
        match self
            .request(RequestKind::BuyExploit {
                library: library.to_owned(),
                version: version.to_owned(),
                exploit: exploit.to_owned(),
                folder: folder.to_owned(),
                compile,
            })
            .await?
        {
            Reply::ExploitPurchase(result) => Ok(result),
            _ => Err(TestClientError::UnexpectedResponse("ExploitPurchase")),
        }
    }

    pub async fn report_library_update(
        &self,
        public_ip: &str,
        library: &str,
    ) -> Result<LibraryReportReply, TestClientError> {
        match self
            .request(RequestKind::ReportLibraryUpdate {
                public_ip: public_ip.to_owned(),
                library: library.to_owned(),
            })
            .await?
        {
            Reply::LibraryReport(result) => Ok(result),
            _ => Err(TestClientError::UnexpectedResponse("LibraryReport")),
        }
    }

    pub async fn release_library_version(
        &self,
        library: &str,
    ) -> Result<LibraryReleaseReply, TestClientError> {
        match self
            .request(RequestKind::ReleaseLibraryVersion {
                library: library.to_owned(),
            })
            .await?
        {
            Reply::LibraryRelease(result) => Ok(result),
            _ => Err(TestClientError::UnexpectedResponse("LibraryRelease")),
        }
    }

    pub async fn setup_guild(&self, guild: GuildSetup) -> Result<(), TestClientError> {
        self.apply_fixture(RequestKind::SetupGuild(guild)).await
    }

    pub async fn query_guilds(
        &self,
        company_ips: &[String],
    ) -> Result<GuildsReply, TestClientError> {
        match self
            .request(RequestKind::QueryGuilds {
                company_ips: company_ips.to_vec(),
            })
            .await?
        {
            Reply::Guilds(result) => Ok(result),
            _ => Err(TestClientError::UnexpectedResponse("Guilds")),
        }
    }

    pub async fn query_traces(&self) -> Result<TracesReply, TestClientError> {
        match self.request(RequestKind::QueryTraces).await? {
            Reply::Traces(result) => Ok(result),
            _ => Err(TestClientError::UnexpectedResponse("Traces")),
        }
    }

    pub async fn end_game(
        &self,
        strikes: u32,
        company_ip: &str,
    ) -> Result<GameEndReply, TestClientError> {
        match self
            .request(RequestKind::EndGame {
                strikes,
                company_ip: company_ip.to_owned(),
            })
            .await?
        {
            Reply::GameEnd(result) => Ok(result),
            _ => Err(TestClientError::UnexpectedResponse("GameEnd")),
        }
    }

    pub async fn query_word_lists(&self) -> Result<WordListsReply, TestClientError> {
        match self.request(RequestKind::QueryWordLists).await? {
            Reply::WordLists(result) => Ok(result),
            _ => Err(TestClientError::UnexpectedResponse("WordLists")),
        }
    }

    async fn apply_fixture(&self, request: RequestKind) -> Result<(), TestClientError> {
        match self.request(request).await? {
            Reply::Application => Ok(()),
            _ => Err(TestClientError::UnexpectedResponse("Application")),
        }
    }
}

#[derive(Debug)]
pub enum ExecutionStep {
    Input,
    End(ExecutionResultReply),
}

impl ExecutionStep {
    fn from_reply(reply: Reply) -> Result<Self, TestClientError> {
        match reply {
            Reply::InputRequest => Ok(Self::Input),
            Reply::ExecutionResult(result) => Ok(Self::End(result)),
            _ => Err(TestClientError::UnexpectedResponse(
                "InputRequest or ExecutionResult",
            )),
        }
    }
}
