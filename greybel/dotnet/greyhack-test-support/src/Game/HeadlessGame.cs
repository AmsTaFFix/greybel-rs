using System.Diagnostics;
using GreyHackTestSupport.Setup;

namespace GreyHackTestSupport.Game;

internal sealed class HeadlessGame : IDisposable
{
    private readonly Process process;

    private HeadlessGame(Process process)
    {
        this.process = process;
    }

    /// <summary>Terminal captures require Unity frame access and therefore a graphics device.</summary>
    private const string WindowWidth = "1280";
    private const string WindowHeight = "800";

    public static HeadlessGame Start(GameLayout game, string log, GameDisplay display)
    {
        var start = CreateStartInfo(game);
        start.ArgumentList.Add("-logFile");
        start.ArgumentList.Add(log);
        if (display != GameDisplay.Window)
        {
            start.ArgumentList.Add("-batchmode");
        }
        if (display == GameDisplay.None)
        {
            start.ArgumentList.Add("-nographics");
        }
        else
        {
            foreach (
                string argument in new[]
                {
                    "-screen-width",
                    WindowWidth,
                    "-screen-height",
                    WindowHeight,
                    "-screen-fullscreen",
                    "0",
                }
            )
            {
                start.ArgumentList.Add(argument);
            }
        }
        start.Environment["SteamAppId"] = Steam.AppId;
        Process process =
            Process.Start(start) ?? throw new TestSupportException("the game doesn't start");
        process.OutputDataReceived += (_, _) => { };
        process.ErrorDataReceived += (_, _) => { };
        process.BeginOutputReadLine();
        process.BeginErrorReadLine();
        return new HeadlessGame(process);
    }

    /// <summary>
    /// BepInEx's doorstop loads with the game through winhttp.dll on Windows, and through run_bepinex.sh elsewhere,
    /// started by nohup so the hangup of the terminal that started the session doesn't end the game.
    /// </summary>
    private static ProcessStartInfo CreateStartInfo(GameLayout game)
    {
        var start = new ProcessStartInfo(
            OperatingSystem.IsWindows() ? game.Executable : "/usr/bin/nohup"
        )
        {
            WorkingDirectory = game.Folder,
            RedirectStandardOutput = true,
            RedirectStandardError = true,
        };
        if (!OperatingSystem.IsWindows())
        {
            start.ArgumentList.Add(Path.Combine(game.Folder, "run_bepinex.sh"));
            start.ArgumentList.Add(game.Executable);
        }
        return start;
    }

    public bool IsExitComplete => process.HasExited;

    public int ExitCode => process.ExitCode;

    public void Dispose()
    {
        try
        {
            if (!process.HasExited)
            {
                process.Kill(entireProcessTree: true);
                process.WaitForExit();
            }
        }
        catch (InvalidOperationException) { }
        process.Dispose();
    }
}
