using GreyHackMessageHook.TerminalExtension;

namespace GreyHackMessageHook.Tests;

public class SnapshotDebounceTests
{
    private static readonly TerminalState State = new(640, 360, 640, 360, DockSide.Top, 0);

    [Fact]
    public void ShouldSendAfterTwentyMillisecondsWithoutAChange()
    {
        var debounce = new SnapshotDebounce();

        Assert.False(debounce.IsDue(1, State, true, 1000));
        Assert.False(debounce.IsDue(1, State, true, 1019));
        Assert.True(debounce.IsDue(1, State, true, 1020));
    }

    [Fact]
    public void ShouldPostponeWhileChangesFollowWithinTwentyMilliseconds()
    {
        var debounce = new SnapshotDebounce();

        Assert.False(debounce.IsDue(1, State, true, 1000));
        Assert.False(debounce.IsDue(2, State, true, 1015));
        Assert.False(debounce.IsDue(3, State, true, 1030));
        Assert.True(debounce.IsDue(3, State, true, 1050));
    }

    [Fact]
    public void ShouldSendOneHundredMillisecondsAfterTheFirstChangeWhateverFollows()
    {
        var debounce = new SnapshotDebounce();
        uint changeCount = 0;

        for (uint time = 1000; time < 1100; time += 10)
        {
            Assert.False(debounce.IsDue(++changeCount, State, true, time));
        }

        Assert.True(debounce.IsDue(++changeCount, State, true, 1100));
    }

    [Fact]
    public void ShouldCountALayoutChangeAsAChange()
    {
        var debounce = new SnapshotDebounce();
        var maximization = new TerminalState(1793, 993, 1793, 993, DockSide.Top, 0);

        Assert.False(debounce.IsDue(0, State, true, 1000));
        Assert.False(debounce.IsDue(0, maximization, true, 1015));
        Assert.True(debounce.IsDue(0, maximization, true, 1035));
    }

    [Fact]
    public void ShouldStartANewWaitAfterASend()
    {
        var debounce = new SnapshotDebounce();

        Assert.False(debounce.IsDue(1, State, true, 1000));
        Assert.True(debounce.IsDue(1, State, true, 1090));
        debounce.Reset();

        Assert.False(debounce.IsDue(2, State, true, 1095));
        Assert.True(debounce.IsDue(2, State, true, 1115));
    }

    [Fact]
    public void ShouldSendNothingWhileNoSnapshotIsDue()
    {
        var debounce = new SnapshotDebounce();

        Assert.False(debounce.IsDue(1, State, false, 1000));
        Assert.False(debounce.IsDue(1, State, false, 1200));
    }

    [Fact]
    public void ShouldWaitFromTheChangeThatMakesASnapshotDueAgain()
    {
        var debounce = new SnapshotDebounce();

        Assert.False(debounce.IsDue(1, State, false, 1000));
        Assert.False(debounce.IsDue(2, State, true, 1200));
        Assert.True(debounce.IsDue(2, State, true, 1220));
    }

    [Fact]
    public void ShouldCountTheChangeCountWrappingAsAChange()
    {
        var debounce = new SnapshotDebounce();

        Assert.False(debounce.IsDue(uint.MaxValue, State, true, uint.MaxValue - 5));
        Assert.False(debounce.IsDue(0, State, true, 4));
        Assert.True(debounce.IsDue(0, State, true, 24));
    }
}
