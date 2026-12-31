using GreyHackTestSupport.Game;
using GreyHackTestSupport.Platform;
using GreyHackTestSupport.Session;
using GreyHackTestSupport.Tests.Support;

namespace GreyHackTestSupport.Tests.Session;

public class SessionFileTests
{
    [Fact]
    public void ShouldReadNoLiveSessionWhoseHostIsMissing()
    {
        using var folder = new TemporaryFolder();
        var session = new SessionFile(new WorkFolder(folder.Path));
        session.Write(
            new SessionRecord(int.MaxValue, new GameConnection(4100, 4200, "player.log"), "hash")
        );

        SessionRecord? live = session.ReadLive();

        Assert.NotNull(session.Read());
        Assert.Null(live);
    }

    [Fact]
    public void ShouldReadNoLiveSessionWhosePortsDontListen()
    {
        using var folder = new TemporaryFolder();
        var session = new SessionFile(new WorkFolder(folder.Path));
        int port = LocalPort.Resolve(0);
        session.Write(
            new SessionRecord(
                (uint)Environment.ProcessId,
                new GameConnection((ushort)port, (ushort)port, "player.log"),
                "hash"
            )
        );

        SessionRecord? live = session.ReadLive();

        Assert.Null(live);
    }

    [Fact]
    public void ShouldFindASessionIdleOnlyAfterItsTimeout()
    {
        using var folder = new TemporaryFolder();
        var session = new SessionFile(new WorkFolder(folder.Path));
        session.Write(
            new SessionRecord(
                (uint)Environment.ProcessId,
                new GameConnection(4100, 4200, "player.log"),
                "hash"
            )
        );
        session.UpdateLastUse();

        bool idleNow = session.IsIdle(TimeSpan.FromMinutes(1));
        bool idleWithoutTimeout = session.IsIdle(TimeSpan.FromMinutes(-1));

        Assert.False(idleNow);
        Assert.True(idleWithoutTimeout);
    }

    [Fact]
    public void ShouldClearTheStopRequestWithTheSession()
    {
        using var folder = new TemporaryFolder();
        var session = new SessionFile(new WorkFolder(folder.Path));
        session.Write(
            new SessionRecord(
                (uint)Environment.ProcessId,
                new GameConnection(4100, 4200, "player.log"),
                "hash"
            )
        );
        session.RequestStop();

        bool hasStopRequest = session.HasStopRequest;
        session.Clear();

        Assert.True(hasStopRequest);
        Assert.False(session.HasStopRequest);
        Assert.Null(session.Read());
    }

    [Fact]
    public void ShouldRoundTripSessionExit()
    {
        using var folder = new TemporaryFolder();
        var session = new SessionFile(new WorkFolder(folder.Path));
        File.WriteAllText(Path.Combine(folder.Path, "player.log"), "first\nlast");
        session.WriteExit(
            "the game exited on its own",
            137,
            Path.Combine(folder.Path, "player.log")
        );
        SessionExit? readExit = session.ReadExit();

        Assert.NotNull(readExit);
        Assert.Equal("the game exited on its own", readExit.Reason);
        Assert.Equal(137, readExit.GameExitCode);
        Assert.Equal(["first", "last"], readExit.LogTail);
        Assert.EndsWith(
            ": the game exited on its own, game exit code 137",
            SessionFile.DescribeExit(readExit)
        );
    }
}
