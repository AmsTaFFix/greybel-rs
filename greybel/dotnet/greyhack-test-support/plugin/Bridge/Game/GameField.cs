using System.Reflection;

namespace GreyHackTestSupport.Plugin.Bridge.Game;

internal static class GameField
{
    public static readonly FieldInfo ApplianceOverrideSettings = typeof(ConfigOS).GetField(
        "overrideSettings",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly FieldInfo AppliancePower = typeof(SmartAppConfigOS).GetField(
        "power",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly FieldInfo ApplianceRecoveryTime = typeof(SmartAppConfigOS).GetField(
        "brokenUntil",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly FieldInfo ApplianceTemperature = typeof(SmartAppConfigOS).GetField(
        "temperature",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly FieldInfo ClockCurrentTime = typeof(Clock).GetField(
        "currentTime",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly FieldInfo ComputerTheme = typeof(PlayerComputer).GetField(
        "theme",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly FieldInfo CoinNextCycle = typeof(BlockchainSystem.Coin).GetField(
        "nextCycle",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly FieldInfo RouterHomeNetwork = typeof(RouterConfigOS).GetField(
        "isHomeNetwork",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly MethodInfo PaymentRunPayment = typeof(BankSubs.Payment).GetMethod(
        "RunPayment",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly FieldInfo CtfCooldown = typeof(MissionsHelperServer).GetField(
        "ctfCooldown",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly FieldInfo ExploitMemZone = typeof(Exploit).GetField(
        "memZoneAddress",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly FieldInfo ExploitOnlyHide = typeof(Exploit).GetField(
        "onlyHide",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly FieldInfo ExploitPart = typeof(Exploit).GetField(
        "partSelected",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly FieldInfo ExploitVulnerab = typeof(Exploit).GetField(
        "vulnerab",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly FieldInfo FileSize = typeof(FileSystem.Fichero).GetField(
        "size",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly FieldInfo FileType = typeof(FileSystem.Fichero).GetField(
        "typeFile",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly FieldInfo LanNpcOwner = typeof(LanPcInfo).GetField(
        "npcOwner",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly FieldInfo NetworkGlobalLan = typeof(NetworkLan).GetField(
        "globalLan",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly FieldInfo NpcLicensePlate = typeof(NpcInfo).GetField(
        "licensePlate",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly FieldInfo VersionsExploits = typeof(VersionsControl).GetField(
        "exploits",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly FieldInfo LibraryVersion = typeof(Library).GetField(
        "version",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly FieldInfo NpcForcedLoginEnd = typeof(NpcInfo).GetField(
        "dateForceLogin",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly FieldInfo NpcLateUntil = typeof(NpcInfo).GetField(
        "lateUntil",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly FieldInfo NetworkTrafficCredentials = typeof(NetworkLan).GetField(
        "trafficCredentials",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly FieldInfo NpcIntelligence = typeof(NpcInfo).GetField(
        "inteligencia",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly FieldInfo NpcPcExperience = typeof(NpcInfo).GetField(
        "expPcs",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly FieldInfo NpcWorkPerformance = typeof(NpcInfo).GetField(
        "workPerformance",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly FieldInfo RouterLibraryVersions =
        typeof(ServerMap.HelperLibVersions).GetField(
            "libVersions",
            BindingFlags.Instance | BindingFlags.NonPublic
        );

    public static readonly FieldInfo TrafficCooldown = typeof(PlayerHelperServer).GetField(
        "cooldownTraffic",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly FieldInfo WalletLastPasswordReset =
        typeof(BlockchainSystem.Wallet).GetField(
            "lastPassReset",
            BindingFlags.Instance | BindingFlags.NonPublic
        );

    public static readonly FieldInfo StocksHolders = typeof(StocksCompany).GetField(
        "stocks",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly FieldInfo GameOverStrikes = typeof(PlayerHelperServer).GetField(
        "gameOverCont",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly FieldInfo ActiveTraces = typeof(ActiveTraceSystem).GetField(
        "activeTraces",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly FieldInfo PassiveQueue = typeof(PassiveTrace).GetField(
        "nextRemoteNetID",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly FieldInfo TerminalScriptWindow = typeof(Terminal).GetField(
        "scriptWindow",
        BindingFlags.Instance | BindingFlags.NonPublic
    );
}
