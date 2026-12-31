using GreyHackMessageHook.TerminalExtension;

namespace GreyHackMessageHook.Tests;

public class TerminalKeyboardTests
{
    private const int KeyW = 119;
    private const int LeftArrow = 276;

    [Fact]
    public void ShouldPressEveryKeyDownUntilItsKeyUp()
    {
        var recorder = new SnapshotRecorder();
        var keyboard = new TerminalKeyboard(recorder);

        keyboard.ReadKeyDown(KeyW, null, 0);
        keyboard.ReadKeyDown(0, "w", 0);
        keyboard.ReadKeyDown(LeftArrow, "LeftArrow", 5);
        keyboard.ReadKeyDown(KeyW, "w", 40);
        Response.Snapshot both = TakeSnapshot(recorder, 50);

        keyboard.ReadKeyUp(LeftArrow);
        Response.Snapshot one = TakeSnapshot(recorder, 60);

        Assert.Equal(new[] { "w", "LeftArrow" }, ReadTexts(both.Input!.ActiveKeys));
        Assert.Equal(
            new[] { "w", "LeftArrow" },
            ReadTexts(both.Input!.KeyHistory.Presses.Select(press => press.Key))
        );
        Assert.Equal(new[] { "w" }, ReadTexts(one.Input!.ActiveKeys));
    }

    [Fact]
    public void ShouldReleaseEveryKeyAtAFocusLoss()
    {
        var recorder = new SnapshotRecorder();
        var keyboard = new TerminalKeyboard(recorder);

        keyboard.ReadKeyDown(KeyW, "w", 0);
        keyboard.ReleaseKeys();
        keyboard.ReadKeyUp(KeyW);
        keyboard.ReadKeyDown(KeyW, "w", 10);

        Response.Snapshot snapshot = TakeSnapshot(recorder, 20);

        Assert.Equal(new[] { "w" }, ReadTexts(snapshot.Input!.ActiveKeys));
        Assert.Equal(2, snapshot.Input!.KeyHistory.Presses.Count);
    }

    [Fact]
    public void ShouldPressAnInputKeyOnceUntilItGoesUp()
    {
        var recorder = new SnapshotRecorder();
        var keyboard = new TerminalKeyboard(recorder);

        keyboard.ReadInputKey("a", 0);
        keyboard.ReadInputKey("a", 250);
        Response.Snapshot down = TakeSnapshot(recorder, 260);

        keyboard.ReadInputKey("b", 300);
        keyboard.ReadInputKey("", 320);
        Response.Snapshot up = TakeSnapshot(recorder, 330);

        Assert.Equal(new[] { "a" }, ReadTexts(down.Input!.ActiveKeys));
        Assert.Single(down.Input!.KeyHistory.Presses);
        Assert.Empty(up.Input!.ActiveKeys);
        Assert.Equal(
            new[] { "a", "b" },
            ReadTexts(up.Input!.KeyHistory.Presses.Select(press => press.Key))
        );
    }

    [Fact]
    public void ShouldRetainAnActiveInputKeyThroughAnotherKeysPress()
    {
        var recorder = new SnapshotRecorder();
        var keyboard = new TerminalKeyboard(recorder);

        keyboard.ReadInputKeys(new[] { "a" }, new[] { "a" }, null, 0);
        keyboard.ReadInputKeys(new[] { "b" }, new[] { "a", "b" }, null, 300);
        Response.Snapshot both = TakeSnapshot(recorder, 310);

        keyboard.ReadInputKeys(Array.Empty<string>(), new[] { "a" }, null, 500);
        Response.Snapshot active = TakeSnapshot(recorder, 510);

        keyboard.ReadInputKeys(Array.Empty<string>(), Array.Empty<string>(), null, 700);
        Response.Snapshot up = TakeSnapshot(recorder, 710);

        Assert.Equal(new[] { "a", "b" }, ReadTexts(both.Input!.ActiveKeys));
        Assert.Equal(new[] { "a" }, ReadTexts(active.Input!.ActiveKeys));
        Assert.Empty(up.Input!.ActiveKeys);
        Assert.Equal(
            new[] { "a", "b" },
            ReadTexts(up.Input!.KeyHistory.Presses.Select(press => press.Key))
        );
    }

    [Fact]
    public void ShouldPressATapWithoutAnActiveKey()
    {
        var recorder = new SnapshotRecorder();
        var keyboard = new TerminalKeyboard(recorder);

        keyboard.ReadInputKeys(new[] { "a" }, new[] { "a" }, null, 0);
        keyboard.ReadInputKeys(new[] { "b" }, new[] { "a" }, null, 300);
        Response.Snapshot snapshot = TakeSnapshot(recorder, 310);

        Assert.Equal(new[] { "a" }, ReadTexts(snapshot.Input!.ActiveKeys));
        Assert.Equal(
            new[] { "a", "b" },
            ReadTexts(snapshot.Input!.KeyHistory.Presses.Select(press => press.Key))
        );
    }

    [Fact]
    public void ShouldRecordTheReleaseTimesOfKeysThatHaventRepeated()
    {
        var recorder = new SnapshotRecorder();
        var keyboard = new TerminalKeyboard(recorder);

        keyboard.ReadInputKeys(
            new[] { "a", "w" },
            new[] { "d", "a", "w" },
            new[] { "d" },
            1000,
            new Dictionary<string, int> { ["w"] = 200, ["a"] = 300 }
        );
        Response.Snapshot snapshot = TakeSnapshot(recorder, 1010);

        IReadOnlyList<KeyRelease> releases = snapshot.Input!.Releases!;
        Assert.Equal(new[] { "a", "w" }, ReadTexts(releases.Select(release => release.Key)));
        Assert.Equal(new[] { 1300u, 1200u }, releases.Select(release => release.Time));
    }

    [Fact]
    public void ShouldRecordNoReleaseTimesForATerminalWithKeyUps()
    {
        var recorder = new SnapshotRecorder();
        var keyboard = new TerminalKeyboard(recorder);

        keyboard.ReadInputKeys(
            new[] { "a" },
            new[] { "a" },
            null,
            0,
            new Dictionary<string, int> { ["a"] = 300 }
        );
        Response.Snapshot snapshot = TakeSnapshot(recorder, 10);

        Assert.Null(snapshot.Input!.Releases);
    }

    [Fact]
    public void ShouldRecordAnActiveKeyBeforeCaptureWithoutAPress()
    {
        var recorder = new SnapshotRecorder();
        var keyboard = new TerminalKeyboard(recorder);

        keyboard.ReadInputKeys(Array.Empty<string>(), new[] { "RightArrow" }, null, 0);
        Response.Snapshot snapshot = TakeSnapshot(recorder, 10);

        Assert.Equal(new[] { "RightArrow" }, ReadTexts(snapshot.Input!.ActiveKeys));
        Assert.Empty(snapshot.Input!.KeyHistory.Presses);
    }

    [Fact]
    public void ShouldMoveARepeatPressToTheEndOfTheActiveKeys()
    {
        var recorder = new SnapshotRecorder();
        var keyboard = new TerminalKeyboard(recorder);

        keyboard.ReadInputKeys(new[] { "a" }, new[] { "a" }, null, 0);
        keyboard.ReadInputKeys(new[] { "b" }, new[] { "a", "b" }, null, 100);
        keyboard.ReadInputKeys(new[] { "a" }, new[] { "b", "a" }, null, 200);
        Response.Snapshot snapshot = TakeSnapshot(recorder, 210);

        Assert.Equal(new[] { "b", "a" }, ReadTexts(snapshot.Input!.ActiveKeys));
        Assert.Equal(3, snapshot.Input!.KeyHistory.Presses.Count);
    }

    [Fact]
    public void ShouldRetainAPlayersKeyWhenTheInputKeysRelease()
    {
        var recorder = new SnapshotRecorder();
        var keyboard = new TerminalKeyboard(recorder);

        keyboard.ReadKeyDown(KeyW, "w", 0);
        keyboard.ReadInputKeys(new[] { "w" }, new[] { "w" }, null, 10);
        keyboard.ReadInputKeys(Array.Empty<string>(), Array.Empty<string>(), null, 20);
        Response.Snapshot snapshot = TakeSnapshot(recorder, 30);

        Assert.Equal(new[] { "w" }, ReadTexts(snapshot.Input!.ActiveKeys));
    }

    [Fact]
    public void ShouldRecordTheRepeatKeysOfATerminalWithoutKeyReleases()
    {
        var recorder = new SnapshotRecorder();
        var keyboard = new TerminalKeyboard(recorder);

        keyboard.ReadInputKeys(new[] { "d" }, new[] { "d" }, Array.Empty<string>(), 0);
        Response.Snapshot tap = TakeSnapshot(recorder, 10);

        keyboard.ReadInputKeys(new[] { "d", "d" }, new[] { "d" }, new[] { "d" }, 400);
        Response.Snapshot repeat = TakeSnapshot(recorder, 410);

        keyboard.ReadInputKeys(Array.Empty<string>(), Array.Empty<string>(), null, 700);
        Response.Snapshot release = TakeSnapshot(recorder, 710);

        Assert.Empty(tap.Input!.RepeatKeys!);
        Assert.Equal(new[] { "d" }, ReadTexts(repeat.Input!.RepeatKeys!));
        Assert.Null(release.Input!.RepeatKeys);
    }

    private static Response.Snapshot TakeSnapshot(SnapshotRecorder recorder, uint time)
    {
        return recorder.TakePush(new TerminalState(640, 360, 640, 360, DockSide.Top, 0), time)!;
    }

    private static string?[] ReadTexts(IEnumerable<ushort> keys)
    {
        return keys.Select(key => TerminalKey.ToText(key)).ToArray();
    }
}
