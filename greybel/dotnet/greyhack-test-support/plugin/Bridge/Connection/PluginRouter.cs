using GreyHackTestSupport.Plugin.Bridge.Fixtures;
using GreyHackTestSupport.Plugin.Bridge.Game;
using GreyHackTestSupport.Plugin.Bridge.Scripts;
using GreyHackTestSupport.Plugin.Bridge.Setup;
using GreyHackTestSupport.Plugin.Bridge.State;
using GreyHackTestSupport.Plugin.Bridge.Windows;
using GreyHackTestSupport.Protocol.Provider;

namespace GreyHackTestSupport.Plugin.Bridge.Connection;

internal sealed class PluginRouter(
    TestConnection connection,
    MainThread main,
    PlayerSetup setup,
    NetworkJoin join,
    ScriptRunner scripts,
    StateReader stateReader,
    NetworkFixture networks,
    KernelFixture kernels,
    AccountFixture accounts,
    EconomyFixture economy,
    NpcFixture npcs,
    ClockFixture clock,
    TrafficFixture traffic,
    ApplianceFixture appliances,
    ComputerFixture computer,
    RebootFixture reboot,
    ExploitShopFixture exploitShop,
    BankFixture bank,
    MissionFixture missions,
    GuildFixture guilds,
    ZeroDayFixture zeroDay,
    PlayerTerminalManager terminals,
    HookDesktopManager hookDesktop,
    ThemeFixture themes,
    FrameDelay frameDelay,
    WindowCover windowCover
) : TestSupportPluginRouter
{
    public override void HandleQueryHookRpc(QueryHookRpc message) =>
        hookDesktop.Query(CreateRequester(message.Request, message), message);

    public override void HandleOpenHookPanelRpc(OpenHookPanelRpc message) =>
        hookDesktop.OpenPanel(CreateRequester(message.Request, message), message);

    public override void HandlePressHookPanelEntryRpc(PressHookPanelEntryRpc message) =>
        hookDesktop.PressPanelEntry(CreateRequester(message.Request, message), message);

    public override void HandlePressHookButtonRpc(PressHookButtonRpc message) =>
        hookDesktop.PressButton(CreateRequester(message.Request, message), message);

    public override void HandleCaptureDesktopRpc(CaptureDesktopRpc message) =>
        hookDesktop.Capture(CreateRequester(message.Request, message), message);

    public override void HandleApplyThemeRpc(ApplyThemeRpc message) =>
        Respond(message.Request, message, () => themes.Apply(message));

    public override void HandleQueryMemoryRpc(QueryMemoryRpc message) =>
        Respond(message.Request, message, MemoryReader.Read);

    public override void HandleSetupPlayerRpc(SetupPlayerRpc message) =>
        setup.ReplaceComputer(CreateRequester(message.Request, message));

    public override void HandleConnectNetworkRpc(ConnectNetworkRpc message) =>
        join.ConnectNetwork(CreateRequester(message.Request, message), message);

    public override void HandleWriteFileRpc(WriteFileRpc message) =>
        Respond(message.Request, message, () => computer.WriteFile(message));

    public override void HandleExecuteRpc(ExecuteRpc message) =>
        scripts.Execute(CreateRequester(message.Request, message), message);

    public override void HandleExecuteInTerminalRpc(ExecuteInTerminalRpc message) =>
        scripts.ExecuteInTerminal(CreateRequester(message.Request, message), message);

    public override void HandleCaptureMirrorRpc(CaptureMirrorRpc message) =>
        scripts.CaptureMirror(CreateRequester(message.Request, message), message);

    public override void HandleRunInPlayerTerminalRpc(RunInPlayerTerminalRpc message) =>
        terminals.Run(CreateRequester(message.Request, message), message);

    public override void HandleCapturePlayerTerminalRpc(CapturePlayerTerminalRpc message) =>
        terminals.Capture(CreateRequester(message.Request, message), message);

    public override void HandleCaptureScriptWindowRpc(CaptureScriptWindowRpc message) =>
        terminals.CaptureScriptWindow(CreateRequester(message.Request, message), message);

    public override void HandlePressPlayerTerminalKeyRpc(PressPlayerTerminalKeyRpc message) =>
        terminals.SendKey(CreateRequester(message.Request, message), message);

    public override void HandleTogglePlayerTerminalRegionRpc(
        TogglePlayerTerminalRegionRpc message
    ) => terminals.ToggleRegion(CreateRequester(message.Request, message), message);

    public override void HandleClosePlayerTerminalRpc(ClosePlayerTerminalRpc message) =>
        terminals.Close(CreateRequester(message.Request, message), message);

    public override void HandlePaceFramesRpc(PaceFramesRpc message)
    {
        connection.AddCloseListener(frameDelay.Reset);
        Respond(message.Request, message, () => frameDelay.Apply(message));
    }

    public override void HandleCoverWindowRpc(CoverWindowRpc message)
    {
        connection.AddCloseListener(windowCover.Reset);
        Respond(message.Request, message, () => windowCover.Apply(message));
    }

    public override void HandleExecuteInteractiveRpc(ExecuteInteractiveRpc message) =>
        scripts.ExecuteInteractive(CreateRequester(message.Request, message), message);

    public override void HandleExecuteUntilInputRpc(ExecuteUntilInputRpc message) =>
        scripts.ExecuteUntilInput(CreateRequester(message.Request, message), message);

    public override void HandleTypeInputRpc(TypeInputRpc message) =>
        scripts.SendInput(CreateRequester(message.Request, message), message.Input);

    public override void HandleExecutePairRpc(ExecutePairRpc message) =>
        scripts.ExecutePair(CreateRequester(message.Request, message), message);

    public override void HandleQueryPlayerRpc(QueryPlayerRpc message) =>
        Respond(message.Request, message, stateReader.ReadPlayer);

    public override void HandleQueryFileRpc(QueryFileRpc message) =>
        Respond(message.Request, message, () => stateReader.ReadFile(message));

    public override void HandleQueryNetworkRpc(QueryNetworkRpc message) =>
        Respond(message.Request, message, stateReader.ReadNetwork);

    public override void HandleCreateNetworkRpc(CreateNetworkRpc message) =>
        Respond(message.Request, message, () => networks.Create(message));

    public override void HandleCreateFixtureNetworkRpc(CreateFixtureNetworkRpc message) =>
        Respond(message.Request, message, () => networks.CreateFixture(message));

    public override void HandleSpawnNetworkRpc(SpawnNetworkRpc message) =>
        Respond(message.Request, message, () => networks.Spawn(message));

    public override void HandleDisableNetworkRpc(DisableNetworkRpc message) =>
        Respond(message.Request, message, () => networks.Disable(message));

    public override void HandleForwardServiceRpc(ForwardServiceRpc message) =>
        Respond(message.Request, message, () => networks.ForwardService(message));

    public override void HandleInstallLibraryRpc(InstallLibraryRpc message) =>
        Respond(message.Request, message, () => networks.InstallLibrary(message));

    public override void HandleInstallFixtureLibraryRpc(InstallFixtureLibraryRpc message) =>
        Respond(message.Request, message, () => networks.InstallFixture(message));

    public override void HandleAllowFirewallRpc(AllowFirewallRpc message) =>
        Respond(message.Request, message, () => networks.AllowFirewall(message));

    public override void HandlePrimeFloodRpc(PrimeFloodRpc message) =>
        Respond(message.Request, message, () => networks.PrimeFlood(message));

    public override void HandleSetRouterKernelRequirementRpc(
        SetRouterKernelRequirementRpc message
    ) => Respond(message.Request, message, () => kernels.SetRequirement(message));

    public override void HandleWriteRouterKernelRpc(WriteRouterKernelRpc message) =>
        Respond(message.Request, message, () => kernels.Write(message));

    public override void HandleSetupDebugRpc(SetupDebugRpc message) =>
        Respond(message.Request, message, accounts.CreateDebug);

    public override void HandleSetupCtfRpc(SetupCtfRpc message) =>
        Respond(message.Request, message, () => accounts.CreateCtf(message));

    public override void HandleRateCtfRpc(RateCtfRpc message) =>
        Respond(message.Request, message, () => accounts.WriteCtfScore(message));

    public override void HandleSpawnCtfNetworkRpc(SpawnCtfNetworkRpc message) =>
        Respond(message.Request, message, () => networks.SpawnCtf(message));

    public override void HandleConfigureComputerRpc(ConfigureComputerRpc message) =>
        Respond(message.Request, message, () => computer.Configure(message));

    public override void HandleSetupMailRpc(SetupMailRpc message) =>
        Respond(message.Request, message, () => accounts.CreateMail(message));

    public override void HandleSetupBlockchainRpc(SetupBlockchainRpc message) =>
        Respond(message.Request, message, () => economy.CreateBlockchain(message));

    public override void HandleSetupWalletRpc(SetupWalletRpc message) =>
        Respond(message.Request, message, () => economy.CreateWallet(message));

    public override void HandleConfigureMailRpc(ConfigureMailRpc message) =>
        Respond(message.Request, message, () => accounts.ConfigureMail(message));

    public override void HandleDeleteCtfRpc(DeleteCtfRpc message) =>
        Respond(message.Request, message, () => accounts.DeleteCtf(message));

    public override void HandleConfigureApplianceRpc(ConfigureApplianceRpc message) =>
        Respond(message.Request, message, () => appliances.Configure(message));

    public override void HandleSetupForeignCoinRpc(SetupForeignCoinRpc message) =>
        Respond(message.Request, message, () => economy.CreateForeignCoin(message));

    public override void HandleConfigureEconomyRpc(ConfigureEconomyRpc message) =>
        Respond(message.Request, message, () => economy.Configure(message));

    public override void HandlePromoteAdminRpc(PromoteAdminRpc message) =>
        Respond(message.Request, message, () => npcs.PromoteAdmin(message));

    public override void HandleFireNpcRpc(FireNpcRpc message) =>
        Respond(message.Request, message, () => npcs.FireNpc(message));

    public override void HandleRefreshNpcAccountRpc(RefreshNpcAccountRpc message) =>
        Respond(message.Request, message, () => npcs.RefreshAccount(message));

    public override void HandleConfigZeroDayInfoRpc(ConfigZeroDayInfoRpc message) =>
        Respond(message.Request, message, () => npcs.WriteZeroDayInfo(message));

    public override void HandleSetPhoneAlarmRpc(SetPhoneAlarmRpc message) =>
        Respond(message.Request, message, () => npcs.SetPhoneAlarm(message));

    public override void HandleForceAdminLoginRpc(ForceAdminLoginRpc message) =>
        Respond(message.Request, message, () => npcs.ForceAdminLogin(message));

    public override void HandleReportLibraryUpdateRpc(ReportLibraryUpdateRpc message) =>
        Respond(message.Request, message, () => npcs.ReportLibraryUpdate(message));

    public override void HandleHireRentalAdminRpc(HireRentalAdminRpc message) =>
        Respond(message.Request, message, () => npcs.HireRentalAdmin(message));

    public override void HandleFreezeClockRpc(FreezeClockRpc message) =>
        Respond(message.Request, message, clock.Stop);

    public override void HandleAdvanceClockRpc(AdvanceClockRpc message) =>
        Respond(message.Request, message, () => clock.Advance(message));

    public override void HandleSetupTrafficRpc(SetupTrafficRpc message) =>
        Respond(message.Request, message, traffic.Create);

    public override void HandleTrafficAccidentRpc(TrafficAccidentRpc message) =>
        Respond(message.Request, message, () => traffic.RunAccident(message));

    public override void HandleResetTrafficCooldownRpc(ResetTrafficCooldownRpc message) =>
        Respond(message.Request, message, traffic.ResetCooldown);

    public override void HandleQueryExploitsRpc(QueryExploitsRpc message) =>
        Respond(message.Request, message, () => exploitShop.ReadExploits(message));

    public override void HandleReleaseLibraryVersionRpc(ReleaseLibraryVersionRpc message) =>
        Respond(message.Request, message, () => exploitShop.ReleaseLibraryVersion(message));

    public override void HandleQueryWordListsRpc(QueryWordListsRpc message) =>
        Respond(message.Request, message, missions.ReadWordLists);

    public override void HandleMissionRpc(MissionRpc message) =>
        Respond(message.Request, message, () => missions.ReadMission(message));

    public override void HandleZeroDayRumorRpc(ZeroDayRumorRpc message) =>
        Respond(message.Request, message, () => zeroDay.RunRumorScenario(message));

    public override void HandleZeroDayStateRpc(ZeroDayStateRpc message) =>
        Respond(message.Request, message, () => zeroDay.ConfigureState(message));

    public override void HandleCreateZeroDayChainRpc(CreateZeroDayChainRpc message) =>
        Respond(message.Request, message, () => zeroDay.CreateZeroDayChain(message));

    public override void HandleCreateProceduralMissionRpc(CreateProceduralMissionRpc message) =>
        Respond(message.Request, message, () => zeroDay.CreateProceduralMission(message));

    public override void HandleUnlockDebugLibraryRpc(UnlockDebugLibraryRpc message) =>
        Respond(message.Request, message, () => zeroDay.Unlock(message));

    public override void HandleBuyExploitRpc(BuyExploitRpc message) =>
        exploitShop.CreatePurchase(CreateRequester(message.Request, message), message);

    public override void HandleLockApplianceRpc(LockApplianceRpc message) =>
        Respond(message.Request, message, () => appliances.LockAppliance(message));

    public override void HandleRebootPlayerRpc(RebootPlayerRpc message) =>
        reboot.Restart(CreateRequester(message.Request, message), message);

    public override void HandleDisconnectPlayerRpc(DisconnectPlayerRpc message) =>
        reboot.ReturnToBios(CreateRequester(message.Request, message));

    public override void HandleRentNetworkRpc(RentNetworkRpc message) =>
        Respond(message.Request, message, () => bank.CreateRental(message));

    public override void HandleRentalAdminServiceRpc(RentalAdminServiceRpc message) =>
        Respond(message.Request, message, () => bank.WriteRentalAdmin(message));

    public override void HandleRunPaymentsRpc(RunPaymentsRpc message) =>
        Respond(message.Request, message, bank.RunPayments);

    public override void HandleSetPlayerMoneyRpc(SetPlayerMoneyRpc message) =>
        Respond(message.Request, message, () => bank.SetMoney(message));

    public override void HandleSetupGuildRpc(SetupGuildRpc message) =>
        Respond(message.Request, message, () => guilds.CreateGuild(message));

    public override void HandleQueryGuildsRpc(QueryGuildsRpc message) =>
        Respond(message.Request, message, () => guilds.Read(message));

    public override void HandleQueryTracesRpc(QueryTracesRpc message) =>
        Respond(message.Request, message, guilds.ReadTraces);

    public override void HandleEndGameRpc(EndGameRpc message) =>
        Respond(message.Request, message, () => guilds.EndGame(message));

    public override void HandleRunPaymentRpc(RunPaymentRpc message) =>
        Respond(message.Request, message, () => bank.RunPayment(message));

    private void Respond(
        uint request,
        Typeport.Duplex.Message message,
        System.Func<Reply> operation
    ) => main.Respond(CreateRequester(request, message), operation);

    private Requester CreateRequester(uint request, Typeport.Duplex.Message message)
    {
        UnityEngine.Debug.Log($"GreyHackTestSupport - request {request}: {message.GetType().Name}");
        return new Requester(connection, request);
    }
}
