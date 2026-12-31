namespace GreyHackMessageHook.Tests;

public class FrameWatchdogTests
{
    private static readonly TimeSpan Limit = TimeSpan.FromSeconds(30);
    private static readonly TimeSpan Poll = TimeSpan.FromMilliseconds(5);

    [Fact]
    public async Task ShouldReportAStallWhenTheMainThreadRunsNoProbe()
    {
        long now = 0;
        var watchdog = new FrameWatchdog(_ => now += Limit.Ticks / 4, () => now, Limit, Poll);
        var step = new TaskCompletionSource<bool>();

        bool isStepComplete = await watchdog.Run(step.Task);

        Assert.False(isStepComplete);
        Assert.Equal(
            "Grey Hack stopped responding: its main thread ran nothing for 30 seconds",
            watchdog.StallMessage
        );
    }

    [Fact]
    public async Task ShouldWaitForAStepWhileTheMainThreadRunsProbes()
    {
        long now = 0;
        var watchdog = new FrameWatchdog(
            probe =>
            {
                now += Limit.Ticks / 2;
                probe();
            },
            () => now,
            Limit,
            Poll
        );
        var step = new TaskCompletionSource<bool>();
        Task<bool> run = watchdog.Run(step.Task);

        await Task.Delay(Poll * 20, TestContext.Current.CancellationToken);
        step.SetResult(true);

        Assert.True(await run);
    }

    [Fact]
    public async Task ShouldRethrowTheFailureOfAStep()
    {
        var watchdog = new FrameWatchdog(probe => probe(), () => 0, Limit, Poll);

        await Assert.ThrowsAsync<InvalidOperationException>(() =>
            watchdog.Run(Task.FromException(new InvalidOperationException("step")))
        );
    }
}
