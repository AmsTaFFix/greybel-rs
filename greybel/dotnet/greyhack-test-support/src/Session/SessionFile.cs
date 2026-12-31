using System.Diagnostics;
using GreyHackTestSupport.Game;
using GreyHackTestSupport.Platform;

namespace GreyHackTestSupport.Session;

internal sealed class SessionFile(WorkFolder folder)
{
    private const int LogTailLength = 40;

    public void Write(SessionRecord record) =>
        File.WriteAllText(folder.SessionFile, SchemaJson.Write(SessionRecordCodec.Write, record));

    public SessionRecord? ReadLive()
    {
        SessionRecord? record = Read();
        if (record is null || !IsProcessActive((int)record.Pid))
        {
            return null;
        }
        return
            LocalPort.Listens(record.Connection.Port)
            && LocalPort.Listens(record.Connection.TestPort)
            ? record
            : null;
    }

    public SessionRecord? Read() =>
        File.Exists(folder.SessionFile)
            ? SchemaJson.Read(File.ReadAllText(folder.SessionFile), SessionRecordCodec.Read)
            : null;

    public void UpdateLastUse() => File.SetLastWriteTimeUtc(folder.SessionFile, DateTime.UtcNow);

    public bool IsIdle(TimeSpan idleTimeout) =>
        DateTime.UtcNow - File.GetLastWriteTimeUtc(folder.SessionFile) > idleTimeout;

    /// <summary>A stop signal can't reach the host on every system.</summary>
    public void RequestStop() => File.WriteAllText(folder.StopFile, "");

    /// <summary>On macOS and Linux, a game exit code of 128 + N means signal N.</summary>
    public void WriteExit(string reason, int? gameExitCode, string log) =>
        File.WriteAllText(
            folder.ExitFile,
            SchemaJson.Write(
                SessionExitCodec.Write,
                new SessionExit(
                    DateTimeOffset.Now.ToString("O"),
                    reason,
                    gameExitCode,
                    GameLog.ReadTail(log, LogTailLength)
                )
            )
        );

    public SessionExit? ReadExit() =>
        File.Exists(folder.ExitFile)
            ? SchemaJson.Read(File.ReadAllText(folder.ExitFile), SessionExitCodec.Read)
            : null;

    public bool HasStopRequest => File.Exists(folder.StopFile);

    public void Clear()
    {
        File.Delete(folder.SessionFile);
        File.Delete(folder.StopFile);
    }

    public static bool IsProcessActive(int pid)
    {
        try
        {
            using Process host = Process.GetProcessById(pid);
            return !host.HasExited;
        }
        catch (ArgumentException)
        {
            return false;
        }
    }

    public static string DescribeExit(SessionExit exit)
    {
        string code = exit.GameExitCode is { } exitCode ? $", game exit code {exitCode}" : "";
        string time = DateTimeOffset.Parse(exit.Time).ToString("yyyy-MM-dd HH:mm:ss");
        return $"the previous game session ended at {time}: {exit.Reason}{code}";
    }
}
