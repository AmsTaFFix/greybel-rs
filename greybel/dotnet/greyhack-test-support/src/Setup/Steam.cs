using System.Diagnostics;
using System.Runtime.Versioning;
using GreyHackTestSupport.Platform;
using Microsoft.Win32;

namespace GreyHackTestSupport.Setup;

internal static class Steam
{
    public const string AppId = "605230";

    private static readonly TimeSpan PollInterval = TimeSpan.FromMilliseconds(500);

    private const string WindowsRegistryKey = @"HKEY_CURRENT_USER\Software\Valve\Steam";

    private static string ProcessName => OperatingSystem.IsMacOS() ? "steam_osx" : "steam";

    public static bool IsProcessActive()
    {
        Process[] processes = Process.GetProcessesByName(ProcessName);
        foreach (Process process in processes)
        {
            process.Dispose();
        }
        return processes.Length > 0;
    }

    public static void Start(TimeSpan timeout)
    {
        if (IsProcessActive())
        {
            return;
        }
        if (OperatingSystem.IsWindows())
        {
            StartOnWindows();
        }
        else
        {
            ExternalProcess start = OperatingSystem.IsMacOS()
                ? ExternalProcess.Run("open", "-g", "-j", "-a", "Steam", "--args", "-silent")
                : ExternalProcess.Run("sh", "-c", "nohup steam -silent >/dev/null 2>&1 &");
            if (!start.IsSuccess)
            {
                throw new TestSupportException(
                    $"starting Steam failed with {start.ExitCode}: {start.Error}"
                );
            }
        }
        var deadline = DateTime.UtcNow + timeout;
        while (!IsProcessActive())
        {
            if (DateTime.UtcNow > deadline)
            {
                throw new TestSupportException(
                    $"Steam didn't start within {timeout.TotalSeconds} s"
                );
            }
            Thread.Sleep(PollInterval);
        }
    }

    [SupportedOSPlatform("windows")]
    private static void StartOnWindows()
    {
        if (Registry.GetValue(WindowsRegistryKey, "SteamExe", null) is not string program)
        {
            throw new TestSupportException(
                $"Steam isn't installed: {WindowsRegistryKey} has no SteamExe"
            );
        }
        using Process process =
            Process.Start(new ProcessStartInfo(program, "-silent") { UseShellExecute = true })
            ?? throw new TestSupportException($"{program} doesn't start");
    }
}
