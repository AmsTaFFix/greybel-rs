namespace GreyHackMessageHook.Tests;

public class FrameImageScheduleTests
{
    [Fact]
    public void ShouldSkipFramesForFourTimesTheTimeOfEachImage()
    {
        var schedule = new FrameImageSchedule();

        schedule.ReportImage(0, 10);
        schedule.Start();
        Assert.True(schedule.IsDue(10));

        schedule.ReportImage(10, 20);
        Assert.False(schedule.IsDue(59));
        Assert.True(schedule.IsDue(60));
    }

    [Fact]
    public void ShouldSkipNoFramesAfterTheFirstImageOfANewTerminal()
    {
        var schedule = new FrameImageSchedule();

        schedule.ReportImage(0, 10);
        schedule.ReportImage(10, 20);
        schedule.ReportNewTerminal();
        schedule.ReportImage(60, 130);
        Assert.True(schedule.IsDue(130));

        schedule.ReportImage(130, 140);
        Assert.False(schedule.IsDue(179));
        Assert.True(schedule.IsDue(180));
    }

    [Fact]
    public void ShouldDrawTheFirstFrameAfterAStart()
    {
        var schedule = new FrameImageSchedule();

        schedule.ReportImage(0, 10);
        schedule.ReportImage(10, 1_000);
        schedule.Start();
        Assert.True(schedule.IsDue(1_000));
    }
}
