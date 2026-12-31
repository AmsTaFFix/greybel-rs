using System.Reflection;

namespace GreyHackTestSupport.Plugin.Bridge.Game;

internal static class GameMethod
{
    public static readonly MethodInfo NetworkGetNextIp = typeof(NetworkLan).GetMethod(
        "GetNextIP",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly MethodInfo NetworkAllowMainServicesFw = typeof(NetworkLan).GetMethod(
        "AllowMainServicesFw",
        BindingFlags.Instance | BindingFlags.NonPublic,
        null,
        System.Type.EmptyTypes,
        null
    );

    public static readonly MethodInfo NetworkUpdateNpcsLocalIps = typeof(NetworkLan).GetMethod(
        "UpdateNpcsLocalIps",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly MethodInfo VersionsGeneraExploit = typeof(VersionsControl).GetMethod(
        "GeneraExploit",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    /// <summary>The game calls this when replying to the update-libraries mail.</summary>
    public static readonly MethodInfo PersonaUpdateReportedNetworks = typeof(Persona).GetMethod(
        "UpdateReportedNetworks",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly MethodInfo VersionsMarkVisibleVulnerabilities =
        typeof(VersionsControl).GetMethod(
            "MarkVisibleVulnerabilitiesAsUsed",
            BindingFlags.Instance | BindingFlags.NonPublic
        );

    public static readonly MethodInfo VersionsCheckUpdatePrograms =
        typeof(VersionsControl).GetMethod(
            "CheckUpdatePrograms",
            BindingFlags.Instance | BindingFlags.NonPublic
        );

    /// <summary><c>Terminal.OnGUI</c> updates this while a program polls input.</summary>
    public static readonly MethodInfo TerminalUpdatePollInput = typeof(Terminal).GetMethod(
        "UpdatePollInput",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly MethodInfo TerminalOnGui = typeof(Terminal).GetMethod(
        "OnGUI",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    /// <summary><c>Terminal.OnGUI</c> resets this on key release.</summary>
    public static readonly MethodInfo TerminalResetPollInput = typeof(Terminal).GetMethod(
        "ResetPollInput",
        BindingFlags.Instance | BindingFlags.NonPublic
    );

    public static readonly FieldInfo AppLauncherProgram = typeof(AppLauncher).GetField(
        "program",
        BindingFlags.Instance | BindingFlags.NonPublic
    );
}
