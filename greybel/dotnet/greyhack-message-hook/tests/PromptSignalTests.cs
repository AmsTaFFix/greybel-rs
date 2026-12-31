namespace GreyHackMessageHook.Tests;

public class PromptSignalTests
{
    private const int Rounds = 20000;

    [Fact]
    public void ShouldCompleteEveryWaitThatAPromptOverlaps()
    {
        PromptSignal[] signals = Enumerable
            .Range(0, Rounds)
            .Select(_ => new PromptSignal())
            .ToArray();
        var waits = new Task[Rounds];
        using var start = new Barrier(2);
        var prompts = new Thread(() =>
        {
            foreach (PromptSignal signal in signals)
            {
                start.SignalAndWait(TestContext.Current.CancellationToken);
                signal.Show();
            }
        });

        prompts.Start();
        for (int round = 0; round < Rounds; round++)
        {
            start.SignalAndWait(TestContext.Current.CancellationToken);
            waits[round] = signals[round].Wait(Timeout.Infinite);
        }
        prompts.Join();

        Assert.Equal(0, waits.Count(wait => !wait.IsCompleted));
    }

    [Fact]
    public async Task ShouldWaitForThePromptAfterTheInput()
    {
        var signal = new PromptSignal();

        signal.Show();
        await signal.Wait(Timeout.Infinite);
        signal.Reset();
        Task wait = signal.Wait(Timeout.Infinite);

        Assert.False(wait.IsCompleted);
        signal.Show();
        await wait;
    }

    [Fact]
    public async Task ShouldFailAWaitWhenTheWindowCloses()
    {
        var signal = new PromptSignal();
        Task wait = signal.Wait(Timeout.Infinite);

        signal.Close();

        Exception error = await Assert.ThrowsAsync<Exception>(() => wait);
        Assert.Equal("The window closed before the terminal's prompt", error.Message);
    }

    [Fact]
    public async Task ShouldFailAWaitAtItsTimeout()
    {
        var signal = new PromptSignal();

        TimeoutException error = await Assert.ThrowsAsync<TimeoutException>(() => signal.Wait(10));

        Assert.Equal("The terminal showed no prompt within 10 ms", error.Message);
    }
}
