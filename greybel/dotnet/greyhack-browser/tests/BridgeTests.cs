using GreyHackBrowser.GameBrowser;
using GreyHackBrowser.Native;
using GreyHackBrowser.Tests.Support;

namespace GreyHackBrowser.Tests;

public class BridgeTests
{
    [Fact]
    public void ShouldLoadPagesAndReportTheirStages()
    {
        using var session = new BridgeSession();
        uint view = session.CreateView(40, 20, TestPages.ReportBootstrap);

        session.LoadHtml(view, "<p>stages</p>");
        session.WaitFor(e =>
            e.Kind == BrowserEventKind.Load && e.View == view && e.Stage == BrowserLoadStage.Finish
        );

        Assert.Equal(
            [
                BrowserLoadStage.Begin,
                BrowserLoadStage.WindowObjectReady,
                BrowserLoadStage.DomReady,
                BrowserLoadStage.Finish,
            ],
            session.Events.Where(e => e.Kind == BrowserEventKind.Load).Select(e => e.Stage)
        );
    }

    [Fact]
    public void ShouldPassCommandsFromTheBootstrap()
    {
        using var session = new BridgeSession();
        uint view = session.CreateView(40, 20, TestPages.ReportBootstrap);

        session.LoadHtml(view, "<p>commands</p>");
        session.EvaluateScript(view, "report('button', 'Main ünïcode')");
        session.WaitFor(e => e.Kind == BrowserEventKind.Command);

        var command = Assert.Single(session.Events, e => e.Kind == BrowserEventKind.Command);

        Assert.Equal(
            (view, "button", "Main ünïcode", false),
            (command.View, command.Name, command.Argument, command.IsTrusted)
        );
    }

    [Fact]
    public void ShouldReportTheButtonThePlayerPressed()
    {
        using var session = new BridgeSession();
        uint view = session.CreateView(100, 40, ButtonPressGate.Bootstrap);

        session.LoadHtml(view, TestPages.Buttons);
        session.WaitFor(e =>
            e.Kind == BrowserEventKind.Load && e.Stage == BrowserLoadStage.DomReady
        );
        BridgeSession.Click(view, 10, 25);
        session.WaitFor(e => e.Kind == BrowserEventKind.Command);

        var command = Assert.Single(session.Events, e => e.Kind == BrowserEventKind.Command);

        Assert.Equal(
            ("button", "HackShopTools", true),
            (command.Name, command.Argument, command.IsTrusted)
        );
    }

    [Fact]
    public void ShouldReportTheRealButtonDespiteThePagesScripts()
    {
        using var session = new BridgeSession();
        uint view = session.CreateView(100, 40, ButtonPressGate.Bootstrap);

        session.LoadHtml(
            view,
            TestPages.Buttons
                + "<script>"
                + "Element.prototype.closest = function () { return document.getElementById('Main'); };"
                + "Object.defineProperty(Event.prototype, 'target', { get: function () { return document.getElementById('Main'); } });"
                + "Object.defineProperty(Element.prototype, 'id', { get: function () { return 'Main'; } });"
                + "Function.prototype.call = function () { return document.getElementById('Main'); };"
                + "window.addEventListener('mousedown', function () {"
                + "  document.getElementById('Main').dispatchEvent(new MouseEvent('mousedown', { bubbles: true }));"
                + "}, true);"
                + "</script>"
        );
        session.WaitFor(e =>
            e.Kind == BrowserEventKind.Load && e.Stage == BrowserLoadStage.DomReady
        );
        BridgeSession.Click(view, 10, 25);
        session.WaitFor(e => e.Kind == BrowserEventKind.Command);
        Thread.Sleep(300);
        session.Poll();

        var command = Assert.Single(session.Events, e => e.Kind == BrowserEventKind.Command);

        Assert.Equal(
            ("button", "HackShopTools", true),
            (command.Name, command.Argument, command.IsTrusted)
        );
    }

    [Fact]
    public void ShouldCopyFramesFromTheBottomRowUp()
    {
        using var session = new BridgeSession();
        uint view = session.CreateView(40, 20, TestPages.ReportBootstrap);

        session.LoadHtml(
            view,
            "<style>html, body { margin: 0; }</style>"
                + "<div style='height: 10px; background: #ff0000'></div>"
                + "<div style='height: 10px; background: #0000ff'></div>"
        );
        session.WaitFor(e =>
            e.Kind == BrowserEventKind.Load && e.Stage == BrowserLoadStage.DomReady
        );

        var (width, height, pixels) = session.WaitForFrame(view);

        Assert.Equal((40u, 20u), (width, height));
        Assert.Equal(new byte[] { 255, 0, 0, 255 }, pixels[..4]);
        Assert.Equal(new byte[] { 0, 0, 255, 255 }, pixels[^4..]);
    }
}
