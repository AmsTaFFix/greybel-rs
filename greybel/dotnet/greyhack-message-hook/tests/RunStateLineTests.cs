namespace GreyHackMessageHook.Tests;

public class RunStateLineTests
{
    [Theory]
    [InlineData(RunPhase.Run, 0, 12.4, "Running · 12.4 s")]
    [InlineData(RunPhase.InputWait, 0, 3, "Waiting for input · 3.0 s")]
    [InlineData(RunPhase.Pause, 48, 12.44, "Paused at line 48 · 12.4 s")]
    [InlineData(RunPhase.End, 0, 125, "Ended · 2 min 05 s")]
    [InlineData(RunPhase.Failure, 0, 0.06, "Ended with an error · 0.1 s")]
    public void ShouldDescribeTheStateAndTheTimeSinceTheStart(
        RunPhase phase,
        int line,
        double seconds,
        string text
    )
    {
        Assert.Equal(text, RunStateLine.Create(phase, line, TimeSpan.FromSeconds(seconds)));
    }
}
