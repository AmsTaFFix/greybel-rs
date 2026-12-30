using System.Runtime.CompilerServices;
using GreyHackMessageHook.Protocol.Provider;
using HarmonyLib;

namespace GreyHackMessageHook.Tests;

[Collection(ProxyCollection.Name)]
public class WindowLaunchTests
{
    private const int BashPid = -51;
    private const int WindowPid = 5100;
    private const int TimeoutMs = 1000;

    [Fact]
    public async Task ShouldOpenAWindowWhoseReplyAndPromptArriveDuringTheLaunch()
    {
        Ventana window = CreateWindow(WindowPid);
        using var launch = new WindowLaunch(BashPid, null);

        Ventana programWindow = await launch.Run(
            () =>
            {
                Proxy.Deliver(CreateCommand(WindowPid));
                WindowHandler.EmitNewWindow(window);
                Proxy.Deliver(CreatePrompt(WindowPid));
            },
            TimeoutMs
        );

        Assert.Same(window, programWindow);
        Assert.True(launch.HasPrompt(WindowPid));
    }

    [Fact]
    public async Task ShouldOpenAWindowThatOpensBeforeItsReplyArrives()
    {
        Ventana window = CreateWindow(WindowPid + 1);
        using var launch = new WindowLaunch(BashPid, null);

        Ventana programWindow = await launch.Run(
            () =>
            {
                WindowHandler.EmitNewWindow(CreateWindow(WindowPid + 2));
                WindowHandler.EmitNewWindow(window);
                Proxy.Deliver(CreateCommand(WindowPid + 1));
            },
            TimeoutMs
        );

        Assert.Same(window, programWindow);
        Assert.False(launch.HasPrompt(WindowPid + 1));
    }

    [Fact]
    public async Task ShouldReportACommandTheGameRefuses()
    {
        using var launch = new WindowLaunch(BashPid, null);

        Exception error = await Assert.ThrowsAsync<Exception>(() =>
            launch.Run(
                () => Proxy.Deliver(new CloseConnectionClientRpc(BashPid, "No RAM", false)),
                TimeoutMs
            )
        );

        Assert.Equal("Failed to open command: No RAM", error.Message);
    }

    private static Ventana CreateWindow(int pid)
    {
        var window = (Ventana)RuntimeHelpers.GetUninitializedObject(typeof(Ventana));

        AccessTools.Field(typeof(Ventana), "PID").SetValue(window, pid);
        return window;
    }

    private static SendCommandClientRpc CreateCommand(int pid) =>
        new(BashPid, [], "/usr/bin", pid, [], "fixture", "root", false, "net", []);

    private static InputSentClientRpc CreatePrompt(int pid) =>
        new([], true, false, false, true, true, pid, 0);
}
