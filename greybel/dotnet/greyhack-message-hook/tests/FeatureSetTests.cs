using BepInEx.Configuration;
using GreyHackMessageHook.Payloads;
using GreyHackMessageHook.Protocol.Provider;
using GreyHackMessageHook.TerminalExtension;
using NetworkMessages;

namespace GreyHackMessageHook.Tests;

public class FeatureSetTests
{
    [Theory]
    [InlineData(null, true)]
    [InlineData("terminal-extension", true)]
    [InlineData("other, terminal-extension ,third", true)]
    [InlineData("", false)]
    [InlineData("other,Terminal-Extension", false)]
    public void ParseValues(string? value, bool target)
    {
        Assert.Equal(target, FeatureSet.Contains(value, FeatureSet.TerminalExtension));
    }

    [Fact]
    public void CaptureProgramState()
    {
        bool enabled = false;
        var features = new TerminalFeatureTable(_ => enabled);

        Assert.False(features.IsEnabled(10));
        enabled = true;
        Assert.False(features.IsEnabled(10));
        Assert.True(features.IsEnabled(11));
        features.Remove(10);
        Assert.True(features.IsEnabled(10));
        features.Clear();
        enabled = false;
        Assert.False(features.IsEnabled(11));
    }

    [Fact]
    public void ShouldShowARequestPromptWithoutTheExtension()
    {
        string path = Path.GetTempFileName();
        ConfigEntry<string>? previous = Plugin.Features;
        try
        {
            var config = new ConfigFile(path, false);
            Plugin.Features = config.Bind("General", "Features", "", "test");
            TerminalExtensionHost.Clear();
            string prompt =
                "<size=0>\u001b]gb;0,0,0,1|0,1,1|\u0007</size>Press any key to continue";
            var input = new InputSentClientRpc(
                CompressString.StringCompressor.Zip(prompt),
                true,
                false,
                true,
                false,
                true,
                918274,
                0
            );

            Assert.False(TerminalExtensionHost.ProcessPrompt(input, null!));
            Assert.False(TerminalExtensionHost.HasSession(input.WindowPid));
        }
        finally
        {
            Plugin.Features = previous!;
            TerminalExtensionHost.Clear();
            File.Delete(path);
        }
    }

    [Fact]
    public void ReadEachProgramState()
    {
        var features = new TerminalFeatureTable(pid => pid != 10);

        Assert.False(features.IsEnabled(10));
        Assert.True(features.IsEnabled(11));
    }

    [Fact]
    public void ShouldShowARequestPromptForARunWithoutTheExtension()
    {
        const int pid = 918275;
        string path = Path.GetTempFileName();
        ConfigEntry<string>? previousFeatures = Plugin.Features;
        ConfigEntry<string>? previousExtensions = Plugin.FileExtensions;
        var config = new ConfigFile(path, false);
        Plugin.Features = config.Bind("General", "Features", FeatureSet.TerminalExtension, "test");
        Plugin.FileExtensions = config.Bind("General", "FileExtensions", "src", "test");
        var process = new ContextRegistry.ContextProcess(
            "vanilla-run",
            false,
            null!,
            "/root",
            "/root/main.src",
            "main",
            "",
            null!,
            false,
            new List<string>(),
            null!,
            new List<Breakpoint>()
        )
        {
            Pid = pid,
            HasTerminalExtension = false,
        };
        try
        {
            TerminalExtensionHost.Clear();
            ContextRegistry.Add(process);
            string prompt =
                "<size=0>\u001b]gb;0,0,0,1|0,1,1|\u0007</size>Press any key to continue";
            var input = new InputSentClientRpc(
                CompressString.StringCompressor.Zip(prompt),
                true,
                false,
                true,
                false,
                true,
                pid,
                0
            );
            var print = new PrintSentClientRpc(
                CompressString.StringCompressor.Zip("\u001b]gb;0,1,0,1|1,1,0|\u0007"),
                false,
                pid
            );

            Assert.False(TerminalExtensionHost.ProcessPrompt(input, null!));
            Assert.False(TerminalExtensionHost.ProcessPrint(print, null!));
            Assert.False(TerminalExtensionHost.HasSession(pid));
        }
        finally
        {
            process.Pid = -1;
            ContextRegistry.DisposeContext(process.ContextId);
            Plugin.Features = previousFeatures!;
            Plugin.FileExtensions = previousExtensions!;
            TerminalExtensionHost.Clear();
            File.Delete(path);
        }
    }

    [Fact]
    public void RejectTerminalOutput()
    {
        string path = Path.GetTempFileName();
        ConfigEntry<string>? previous = Plugin.Features;
        try
        {
            var config = new ConfigFile(path, false);
            Plugin.Features = config.Bind("General", "Features", "", "test");
            TerminalExtensionHost.Clear();
            var print = new PrintSentClientRpc(Array.Empty<byte>(), false, 918273);

            Assert.False(TerminalExtensionHost.ProcessPrint(print, null!));
            Plugin.Features.Value = FeatureSet.TerminalExtension;
            Assert.False(TerminalExtensionHost.ProcessPrint(print, null!));
            Assert.False(TerminalExtensionHost.HasSession(print.WindowPid));
            Assert.Null(TerminalExtensionHost.FindSession(print.WindowPid));
        }
        finally
        {
            Plugin.Features = previous!;
            TerminalExtensionHost.Clear();
            File.Delete(path);
        }
    }
}
