namespace GreyHackMessageHook.Tests;

public class TrayJobTests
{
    [Fact]
    public void ShouldListNoJobsWithoutRunsAndDeploys()
    {
        Assert.Empty(TrayJob.Create([], []));
    }

    [Fact]
    public void ShouldListTheRunsThenTheDeploys()
    {
        List<TrayJob> jobs = TrayJob.Create(
            [new RunSummary("context-1", "ticker", "Running · 2.0 s")],
            [
                new DeploySummary("session-1", "doom", "14 of 25 written", 0.5f),
                new DeploySummary(
                    "session-2",
                    "Greybel installer",
                    "Waiting for the previous deploy",
                    0f
                ),
            ]
        );

        Assert.Equal(
            [
                (TrayJobKind.Run, "context-1", "ticker · Running · 2.0 s", -1f),
                (TrayJobKind.Deploy, "session-1", "doom · 14 of 25 written", 0.5f),
                (
                    TrayJobKind.Deploy,
                    "session-2",
                    "Greybel installer · Waiting for the previous deploy",
                    0f
                ),
            ],
            jobs.Select(job => (job.Kind, job.Id, job.GetLine(), job.Fraction))
        );
    }
}
