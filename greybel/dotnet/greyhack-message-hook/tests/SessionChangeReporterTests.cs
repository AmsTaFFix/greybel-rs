using GreyHackMessageHook.Protocol.Provider;
using Typeport.Duplex;

namespace GreyHackMessageHook.Tests;

public class SessionChangeReporterTests
{
    [Fact]
    public void ShouldPublishWhenThePlayerEntersAndExitsASession()
    {
        var notifications = new List<Message>();
        var reporter = new SessionChangeReporter(notifications.Add);

        reporter.Report(new SessionChangeRpc(true, true, "2.1.0", "0.9.7449"));
        reporter.Report(new SessionChangeRpc(false, true, "2.1.0", "0.9.7449"));

        Assert.Equal(
            [true, false],
            notifications.Cast<SessionChangeRpc>().Select(change => change.HasPlayerClient)
        );
    }

    [Fact]
    public void ShouldPublishOnceForARepeatedDisconnect()
    {
        var notifications = new List<Message>();
        var reporter = new SessionChangeReporter(notifications.Add);

        reporter.Report(new SessionChangeRpc(true, false, "2.1.0", "0.9.7449"));
        reporter.Report(new SessionChangeRpc(false, false, "2.1.0", "0.9.7449"));
        reporter.Report(new SessionChangeRpc(false, false, "2.1.0", "0.9.7449"));

        Assert.Equal(2, notifications.Count);
    }

    [Fact]
    public void ShouldPublishNothingWhileNoPlayerEnteredYet()
    {
        var notifications = new List<Message>();
        var reporter = new SessionChangeReporter(notifications.Add);

        reporter.Report(new SessionChangeRpc(false, true, "2.1.0", "0.9.7449"));

        Assert.Empty(notifications);
    }
}
