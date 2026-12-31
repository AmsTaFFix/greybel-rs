use tokio::sync::oneshot;

use crate::TestClientError;
use crate::protocol::test_support::{FixtureTarget, FixtureWeakness, Reply};

pub(super) enum RequestKind {
    SetupPlayer,
    ConnectNetwork {
        public_ip: String,
    },
    WriteFile {
        path: String,
        content: String,
    },
    CreateNetwork {
        public_ip: String,
    },
    CreateFixtureNetwork {
        kind: String,
        layout: String,
        oldest_kernel: bool,
        targets: Vec<FixtureTarget>,
    },
    SetupDebug,
    SetupCtf {
        event_name: String,
    },
    Execute {
        source: String,
        filepath: String,
        basepath: String,
        program_name: String,
    },
    CaptureMirror {
        source: String,
        width: u32,
        height: u32,
        captures: u32,
    },
    ExecuteInteractive {
        source: String,
        filepath: String,
        basepath: String,
        program_name: String,
        inputs: Vec<String>,
    },
    ExecuteUntilInput {
        source: String,
        filepath: String,
        basepath: String,
        program_name: String,
    },
    TypeInput {
        input: String,
    },
    ExecutePair {
        first_source: String,
        second_source: String,
        filepath: String,
        basepath: String,
        program_name: String,
    },
    QueryPlayer,
    QueryFile {
        path: String,
    },
    SetRouterKernelRequirement {
        local_ip: String,
        requirement: u8,
    },
    WriteRouterKernel {
        local_ip: String,
        content: String,
    },
    QueryNetwork,
    InstallLibrary {
        local_ip: String,
        name: String,
        rewards: Vec<u8>,
    },
    InstallFixtureLibrary {
        local_ip: String,
        name: String,
        weaknesses: Vec<FixtureWeakness>,
        register_exploits: bool,
    },
    SetupBlockchain {
        coin_name: String,
        wallet_user: String,
    },
    SetupMail {
        user: String,
        password: String,
    },
    SetupWallet {
        user: String,
        password: String,
    },
    ConfigureEconomy {
        fixture: String,
        coin: String,
        wallet: String,
        subwallet: String,
    },
    ConfigureMail {
        fixture: String,
        address: String,
        sender: String,
    },
    DeleteCtf {
        event_name: String,
    },
    ConfigureAppliance {
        local_ip: String,
        fixture: String,
    },
    SetupForeignCoin {
        coin_name: String,
        user: String,
        password: String,
    },
    ForwardService {
        local_ip: String,
        public_port: u16,
        internal_port: u16,
        service: String,
    },
    LockAppliance {
        local_ip: String,
    },
    PrimeFlood {
        local_ip: String,
    },
    FreezeClock,
    DisableNetwork {
        public_ip: String,
        is_disabled: bool,
    },
    PromoteAdmin {
        public_ip: String,
    },
    FireNpc {
        public_ip: String,
        user: String,
    },
    RefreshNpcAccount {
        public_ip: String,
        user: String,
    },
    ConfigZeroDayInfo {
        public_ip: String,
    },
    SetPhoneAlarm {
        public_ip: String,
        user: String,
        hour: i64,
        minute: i64,
        delete_alarm: bool,
    },
    SetupTraffic,
    TrafficAccident {
        user: String,
        public_ip: String,
        police_ip: String,
    },
    ResetTrafficCooldown,
    HireRentalAdmin {
        public_ip: String,
    },
    SpawnNetwork {
        kind: String,
    },
    AllowFirewall {
        local_ip: String,
    },
    ForceAdminLogin {
        public_ip: String,
    },
    AdvanceClock {
        seconds: u64,
    },
    QueryExploits {
        library: String,
        version: String,
    },
    Mission {
        kind: String,
        index: u32,
    },
    ZeroDayRumor,
    ZeroDayState {
        player_id: String,
        open: bool,
        fresh: bool,
        first_rumor: bool,
        bind_user: String,
        bind_to: String,
    },
    CreateZeroDayChain,
    CreateProceduralMission,
    UnlockDebugLibrary {
        public_ip: String,
        lan_ip: String,
        path: String,
    },
    BuyExploit {
        library: String,
        version: String,
        exploit: String,
        folder: String,
        compile: bool,
    },
    RebootPlayer {
        safe_mode: bool,
    },
    DisconnectPlayer,
    ReportLibraryUpdate {
        public_ip: String,
        library: String,
    },
    ReleaseLibraryVersion {
        library: String,
    },
    RentNetwork {
        public_ip: String,
        amount: i64,
        home: bool,
    },
    RentalAdminService {
        public_ip: String,
        hire: bool,
    },
    RunPayments,
    SetPlayerMoney {
        money: f64,
    },
    SetupGuild(GuildSetup),
    QueryGuilds {
        company_ips: Vec<String>,
    },
    QueryTraces,
    QueryWordLists,
    ExecuteInTerminal {
        source: String,
        filepath: String,
        basepath: String,
        program_name: String,
        safe_terminal: bool,
    },
    EndGame {
        strikes: u32,
        company_ip: String,
    },
    RunPayment {
        kind: String,
    },
    RateCtf {
        event_name: String,
        quality: i64,
        difficulty: i64,
    },
    SpawnCtfNetwork,
    ConfigureComputer {
        local_ip: String,
        fixture: String,
    },
    RunInPlayerTerminal {
        source: String,
        program_name: String,
    },
    CapturePlayerTerminal {
        pid: i32,
        title: String,
    },
    CaptureScriptWindow {
        pid: i32,
        title: String,
        focus: String,
    },
    PressPlayerTerminalKey {
        pid: i32,
        key: String,
    },
    TogglePlayerTerminalRegion {
        pid: i32,
    },
    ClosePlayerTerminal {
        pid: i32,
    },
    PaceFrames {
        frame_milliseconds: u32,
    },
    CoverWindow {
        is_covered: bool,
    },
    QueryHook,
    OpenHookPanel,
    PressHookPanelEntry {
        label: String,
    },
    PressHookButton {
        window: String,
        label: String,
    },
    CaptureDesktop {
        area: String,
        delay: u32,
    },
    ApplyTheme {
        name: String,
    },
    QueryMemory,
}

#[derive(Debug, Clone, Default)]
pub struct GuildSetup {
    pub name: String,
    pub bank_account: String,
    pub total_exp: u32,
    pub investment_perks: u32,
    pub join: bool,
    pub company_ip: String,
    pub crown: bool,
    pub shield_ip: String,
    pub admin_restore_perks: u32,
    pub admin_restore_off: bool,
}

pub(super) struct Request {
    pub kind: RequestKind,
    pub response: oneshot::Sender<Result<Reply, TestClientError>>,
}
