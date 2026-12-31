using GreyHackBrowser.GameBrowser;
using GreyHackBrowser.Tests.Support;

namespace GreyHackBrowser.Tests;

public class ButtonPressGateTests
{
    [Fact]
    public void ShouldFindTheIdsOfPrimaryButtons()
    {
        Assert.Equal(
            ["Main", "Jobs", "Late"],
            ButtonPressGate.FindButtonIds(TestPages.ButtonMarkup)
        );
    }

    [Fact]
    public void ShouldAcceptOnePressOfAButtonDuringInput()
    {
        var gate = new ButtonPressGate();

        gate.Load(TestPages.ButtonMarkup, hasListeners: true);
        gate.RecordPress(10);

        Assert.True(gate.Accept("Main", isTrusted: true, 10.1));
        Assert.False(gate.Accept("Main", isTrusted: true, 10.2));
    }

    [Fact]
    public void ShouldRefusePressesOutsideInputOrTime()
    {
        var gate = new ButtonPressGate();

        gate.Load(TestPages.ButtonMarkup, hasListeners: true);

        Assert.False(gate.Accept("Main", isTrusted: true, 1));

        gate.RecordPress(1);

        Assert.False(gate.Accept("Main", isTrusted: false, 1.1));
        Assert.False(
            gate.Accept("Main", isTrusted: true, 1 + ButtonPressGate.PressTimeoutSeconds + 0.1)
        );
    }

    [Fact]
    public void ShouldRefuseButtonsThePageDoesNotHave()
    {
        var gate = new ButtonPressGate();

        gate.Load(TestPages.ButtonMarkup, hasListeners: true);
        gate.RecordPress(1);

        Assert.False(gate.Accept("Plain", isTrusted: true, 1));
        Assert.False(gate.Accept("HackShopTools", isTrusted: true, 1));
    }

    [Fact]
    public void ShouldRefuseEveryButtonOfAPageWithoutListeners()
    {
        var gate = new ButtonPressGate();

        gate.Load(TestPages.ButtonMarkup, hasListeners: false);
        gate.RecordPress(1);

        Assert.Empty(gate.Ids);
        Assert.False(gate.Accept("Main", isTrusted: true, 1));
    }
}
