using System.Diagnostics;
using System.Globalization;
using System.Reflection;
using GreyHackTestSupport.Game;
using GreyHackTestSupport.Platform;
using GreyHackTestSupport.Setup;

namespace GreyHackTestSupport.Session;

internal static class GameSession
{
    private static readonly TimeSpan StopTimeout = TimeSpan.FromSeconds(10);
    private static readonly TimeSpan HostStartGrace = TimeSpan.FromSeconds(30);
    private static readonly TimeSpan PollInterval = TimeSpan.FromMilliseconds(100);

    public static int Start(GameOptions options, TimeSpan idleTimeout, TextWriter output)
    {
        using WorkFolderLock sessionLock = options.WorkFolder.LockSession();
        var session = new SessionFile(options.WorkFolder);
        SessionRecord? record = session.ReadLive();
        if (record is null)
        {
            ReportPreviousEnd(session);
        }
        if (record is not null && record.SourceHash != PluginBuildTable.ComputeSourceHash())
        {
            StopHost(session);
            record = null;
        }
        if (record is null)
        {
            session.Clear();
            record = StartHost(options, idleTimeout, session);
        }
        session.UpdateLastUse();
        output.WriteLine(SchemaJson.Write(GameConnectionCodec.Write, record.Connection));
        return 0;
    }

    public static int Stop(WorkFolder folder)
    {
        using WorkFolderLock sessionLock = folder.LockSession();
        StopHost(new SessionFile(folder));
        return 0;
    }

    /// <summary>SIGKILL terminates the host without removing its session file.</summary>
    private static void ReportPreviousEnd(SessionFile session)
    {
        if (session.Read() is { } stale && !SessionFile.IsProcessActive((int)stale.Pid))
        {
            session.WriteExit(
                $"the session host (process {stale.Pid}) ended without cleanup, killed by a signal it can't handle",
                null,
                stale.Connection.Log
            );
        }
        if (session.ReadExit() is { } exit)
        {
            Console.Error.WriteLine($"[greyhack-test-support] {SessionFile.DescribeExit(exit)}");
        }
    }

    private static void StopHost(SessionFile session)
    {
        session.RequestStop();
        if (session.Read() is { } record)
        {
            try
            {
                using Process host = Process.GetProcessById((int)record.Pid);
                host.WaitForExit(StopTimeout);
            }
            catch (ArgumentException) { }
        }
        session.Clear();
    }

    private static SessionRecord StartHost(
        GameOptions options,
        TimeSpan idleTimeout,
        SessionFile session
    )
    {
        using Process host = StartHostProcess(options, idleTimeout);
        var deadline = DateTime.UtcNow + options.Timeout + HostStartGrace;
        while (DateTime.UtcNow < deadline)
        {
            if (session.ReadLive() is { } record)
            {
                return record;
            }
            if (host.HasExited)
            {
                throw new TestSupportException($"the game host exited with {host.ExitCode}");
            }
            Thread.Sleep(PollInterval);
        }
        session.RequestStop();
        throw new TestSupportException("the game session didn't become ready");
    }

    private static Process StartHostProcess(GameOptions options, TimeSpan idleTimeout)
    {
        string executable = Environment.ProcessPath ?? "dotnet";
        var start = new ProcessStartInfo(executable)
        {
            UseShellExecute = false,
            RedirectStandardOutput = true,
            RedirectStandardError = true,
        };
        if (
            Path.GetFileNameWithoutExtension(executable)
                .Equals("dotnet", StringComparison.OrdinalIgnoreCase)
        )
        {
            start.ArgumentList.Add("exec");
            start.ArgumentList.Add(
                Assembly.GetEntryAssembly()?.Location
                    ?? throw new TestSupportException("the tool has no entry assembly")
            );
        }
        foreach (string argument in GetHostArguments(options, idleTimeout))
        {
            start.ArgumentList.Add(argument);
        }
        HandleInheritance.DisableForOutput();
        Process host =
            Process.Start(start) ?? throw new TestSupportException("the game host doesn't start");
        host.ErrorDataReceived += (_, line) =>
        {
            if (line.Data is not null)
            {
                Console.Error.WriteLine(line.Data);
            }
        };
        host.BeginOutputReadLine();
        host.BeginErrorReadLine();
        return host;
    }

    private static IEnumerable<string> GetHostArguments(
        GameOptions options,
        TimeSpan idleTimeout
    ) =>
        [
            "game",
            "host",
            "--work-folder",
            options.WorkFolder.Folder,
            "--bepinex",
            ((int)options.Major).ToString(CultureInfo.InvariantCulture),
            "--port",
            options.Port.ToString(CultureInfo.InvariantCulture),
            "--test-port",
            options.TestPort.ToString(CultureInfo.InvariantCulture),
            "--timeout",
            options.Timeout.TotalSeconds.ToString(CultureInfo.InvariantCulture),
            "--idle-timeout",
            idleTimeout.TotalSeconds.ToString(CultureInfo.InvariantCulture),
            "--display",
            options.Display.ToString(),
        ];
}
