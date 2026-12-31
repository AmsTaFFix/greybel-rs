using System.Runtime.InteropServices;
using GreyHackTestSupport.Platform;
using GreyHackTestSupport.Session;
using GreyHackTestSupport.Setup;

namespace GreyHackTestSupport.Game;

internal sealed class GameInstance : IDisposable
{
    private static readonly TimeSpan SteamStartTimeout = TimeSpan.FromSeconds(60);
    private static readonly TimeSpan PollInterval = TimeSpan.FromMilliseconds(500);
    private static readonly TimeSpan SessionPollInterval = TimeSpan.FromMilliseconds(250);

    private readonly WorkFolder folder;
    private readonly WorkFolderLock folderLock;
    private readonly List<PosixSignalRegistration> signals = [];
    private HeadlessGame? headless;
    private string sourceHash = "";

    private GameInstance(WorkFolder folder)
    {
        this.folder = folder;
        folderLock = folder.LockGame();
    }

    public GameConnection Connection { get; private set; } = new(0, 0, "");

    public static GameInstance Start(GameOptions options)
    {
        var game = new GameInstance(options.WorkFolder);
        try
        {
            game.StartGame(options);
            return game;
        }
        catch
        {
            game.Dispose();
            throw;
        }
    }

    public int RunForStandardInput()
    {
        var input = new Thread(() => Console.In.ReadToEnd()) { IsBackground = true };
        input.Start();
        while (input.IsAlive)
        {
            ThrowOnExit("while it ran");
            input.Join(PollInterval);
        }
        return 0;
    }

    public int RunAsSession(TimeSpan idleTimeout)
    {
        var session = new SessionFile(folder);
        session.Write(new SessionRecord((uint)Environment.ProcessId, Connection, sourceHash));
        foreach (PosixSignal signal in new[] { PosixSignal.SIGTERM, PosixSignal.SIGINT })
        {
            signals.Add(
                PosixSignalRegistration.Create(
                    signal,
                    _ =>
                    {
                        session.WriteExit(
                            $"the session host received {signal} and stopped the game",
                            null,
                            Connection.Log
                        );
                        session.Clear();
                    }
                )
            );
        }
        while (!Headless.IsExitComplete && !session.HasStopRequest && !session.IsIdle(idleTimeout))
        {
            Thread.Sleep(SessionPollInterval);
        }
        WriteSessionEnd(session, idleTimeout);
        Headless.Dispose();
        session.Clear();
        return 0;
    }

    private void WriteSessionEnd(SessionFile session, TimeSpan idleTimeout)
    {
        if (Headless.IsExitComplete)
        {
            session.WriteExit("the game exited on its own", Headless.ExitCode, Connection.Log);
            return;
        }
        string reason = session.HasStopRequest
            ? "a stop request (game stop, or game start after the plugins changed)"
            : $"no game start for {idleTimeout.TotalSeconds} s (the idle timeout)";
        session.WriteExit(reason, null, Connection.Log);
    }

    public void Dispose()
    {
        foreach (PosixSignalRegistration signal in signals)
        {
            signal.Dispose();
        }
        headless?.Dispose();
        folderLock.Dispose();
    }

    private HeadlessGame Headless =>
        headless ?? throw new InvalidOperationException("the game hasn't started");

    private void StartGame(GameOptions options)
    {
        var timer = new StartupTimer();
        GameClone.Ensure(SetupTool.Locate().Folder, folder.Clone);
        timer.Finish("game-clone");
        GameLayout game = SetupTool.Read(folder.Clone);
        BepInExSetup.Ensure(folder, game, options.Major);
        timer.Finish("bepinex-setup");
        sourceHash = PluginBuildTable.ComputeSourceHash();
        PluginBuildTable.Install(folder, game, options.Major);
        timer.Finish("plugin-install");
        int port = LocalPort.Resolve(options.Port);
        int testPort = LocalPort.Resolve(options.TestPort);
        SetupTool.SetPort(game, port);
        if (options.Features is { } features)
        {
            SetupTool.SetFeatures(game, features);
        }
        TestSupportConfig.SetPorts(game, testPort, LocalPort.Resolve(0));
        Steam.Start(SteamStartTimeout);
        timer.Finish("steam-start");
        Connection = new GameConnection((ushort)port, (ushort)testPort, folder.PlayerLog);
        File.Delete(Connection.Log);
        headless = HeadlessGame.Start(game, Connection.Log, options.Display);
        foreach (PosixSignal signal in new[] { PosixSignal.SIGTERM, PosixSignal.SIGINT })
        {
            signals.Add(PosixSignalRegistration.Create(signal, _ => headless.Dispose()));
        }
        signals.Add(
            PosixSignalRegistration.Create(PosixSignal.SIGHUP, context => context.Cancel = true)
        );
        WaitForStartup(options.Timeout);
        timer.Finish("desktop-ready");
        timer.FinishTotal();
    }

    private void WaitForStartup(TimeSpan timeout)
    {
        var deadline = DateTime.UtcNow + timeout;
        while (DateTime.UtcNow < deadline)
        {
            ThrowOnExit("before loading single player (is Steam logged in?)");
            if (
                GameLog.Contains(Connection.Log, GameLog.DesktopReady)
                && LocalPort.Listens(Connection.Port)
                && LocalPort.Listens(Connection.TestPort)
            )
            {
                return;
            }
            Thread.Sleep(PollInterval);
        }
        throw GameLog.CreateFailure(
            $"the game didn't load single player and boot within {timeout.TotalSeconds} s",
            Connection.Log
        );
    }

    private void ThrowOnExit(string when)
    {
        if (Headless.IsExitComplete)
        {
            throw GameLog.CreateFailure(
                $"the game exited with {Headless.ExitCode} {when}",
                Connection.Log
            );
        }
    }
}
