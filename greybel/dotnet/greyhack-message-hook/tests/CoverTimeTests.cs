namespace GreyHackMessageHook.Tests;

public class CoverTimeTests
{
    private long now;

    [Fact]
    public void ShouldMeasureNothingWhileTheWindowShows()
    {
        var time = new CoverTime(() => now);

        time.Update(false);
        now = ToTicks(5);
        time.Update(false);

        Assert.Equal(TimeSpan.Zero, time.Measure());
        Assert.False(time.IsCovered);
    }

    [Fact]
    public void ShouldAddEachCoveredStretch()
    {
        var time = new CoverTime(() => now);

        now = ToTicks(1);
        time.Update(true);
        now = ToTicks(3);
        time.Update(false);
        now = ToTicks(4);
        time.Update(true);
        now = ToTicks(4.5);
        time.Update(false);
        now = ToTicks(10);

        Assert.Equal(TimeSpan.FromSeconds(2.5), time.Measure());
    }

    [Fact]
    public void ShouldRetainTheStartOfACoverAcrossRepeatedUpdates()
    {
        var time = new CoverTime(() => now);

        now = ToTicks(1);
        time.Update(true);
        now = ToTicks(2);
        time.Update(true);
        now = ToTicks(4);
        time.Update(false);

        Assert.Equal(TimeSpan.FromSeconds(3), time.Measure());
    }

    [Fact]
    public void ShouldIncludeTheCurrentCover()
    {
        var time = new CoverTime(() => now);

        now = ToTicks(1);
        time.Update(true);
        now = ToTicks(2.5);

        Assert.Equal(TimeSpan.FromSeconds(1.5), time.Measure());
        Assert.True(time.IsCovered);
    }

    [Fact]
    public void ShouldCountOnlyTheCoverWithinARunThatStartsWhileCovered()
    {
        var time = new CoverTime(() => now);

        now = ToTicks(1);
        time.Update(true);
        now = ToTicks(5);
        TimeSpan start = time.Measure();
        now = ToTicks(7);
        time.Update(false);
        now = ToTicks(9);

        Assert.Equal(TimeSpan.FromSeconds(2), time.Measure() - start);
    }

    [Fact]
    public void ShouldCountOnlyTheCoverWithinARunThatEndsWhileCovered()
    {
        var time = new CoverTime(() => now);

        now = ToTicks(1);
        time.Update(true);
        now = ToTicks(2);
        time.Update(false);
        now = ToTicks(3);
        TimeSpan start = time.Measure();
        now = ToTicks(4);
        time.Update(true);
        now = ToTicks(6.5);
        TimeSpan end = time.Measure();
        now = ToTicks(20);

        Assert.Equal(TimeSpan.FromSeconds(2.5), end - start);
    }

    [Fact]
    public void ShouldCountNothingForARunBetweenCovers()
    {
        var time = new CoverTime(() => now);

        now = ToTicks(1);
        time.Update(true);
        now = ToTicks(2);
        time.Update(false);
        TimeSpan start = time.Measure();
        now = ToTicks(5);
        TimeSpan end = time.Measure();
        time.Update(true);
        now = ToTicks(8);

        Assert.Equal(TimeSpan.Zero, end - start);
    }

    private static long ToTicks(double seconds)
    {
        return TimeSpan.FromSeconds(seconds).Ticks;
    }
}
