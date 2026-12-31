using GreyHackUtil.Contracts;
using GreyHackUtil.Extraction;
using GreyHackUtil.Tests.Support;
using static GreyHackUtil.Tests.Support.WindowSetup;

namespace GreyHackUtil.Tests;

public class WindowTests
{
    [Theory]
    [InlineData("Finder", "SendOwnPid")]
    [InlineData("Finder", "SendOwnPidField")]
    [InlineData("Finder", "SendOwnPidLocal")]
    [InlineData("Finder", "SendOtherWindowPid")]
    [InlineData("Finder", "SendPidParameter")]
    [InlineData("Panel", "SendWindowPidField")]
    public void ShouldFollowAPidOfAWindowToGetPid(string type, string method)
    {
        var (reader, value, scope) = WindowGame.FindSentValue(type, method);

        bool pid = reader.HasPid(value, scope);

        Assert.True(pid);
    }

    [Theory]
    [InlineData("Finder", "SendNumber")]
    [InlineData("Finder", "SendNumberParameter")]
    [InlineData("Finder", "SendCallbackPid")]
    [InlineData("Panel", "SendNumberField")]
    public void ShouldTakeNoOtherValueForAWindowPid(string type, string method)
    {
        var (reader, value, scope) = WindowGame.FindSentValue(type, method);

        bool pid = reader.HasPid(value, scope);

        Assert.False(pid);
    }

    [Theory]
    [InlineData("SendOwnPid", true)]
    [InlineData("SendOwnPidField", true)]
    [InlineData("SendOwnPidLocal", true)]
    [InlineData("SendOtherWindowPid", false)]
    [InlineData("SendNumber", false)]
    public void ShouldDistinguishAWindowOwnPidFromAnotherWindowPid(
        string method,
        bool expectedOwnPid
    )
    {
        var (reader, value, scope) = WindowGame.FindSentValue("Finder", method);

        bool own = reader.HasOwnPid(value, scope);

        Assert.Equal(expectedOwnPid, own);
    }

    [Fact]
    public void ShouldTakeTheSendersOwnPidOverItsParentsForTheWindow()
    {
        var message = new MessageContract { Name = "UpdateSettingsServerRpc" };
        FieldContract[] fields =
        [
            CreateIntField("port"),
            CreateIntField("parentPID"),
            CreateIntField("windowPID"),
        ];
        SentLayout layout = CreateSentLayout(
            CreateValue(),
            CreateValue(window: true),
            CreateValue(window: true, own: true)
        );
        var warnings = new List<string>();

        string? window = WindowReader.FindSenderWindow(message, fields, [layout], warnings);

        Assert.Equal("windowPID", window);
        Assert.Empty(warnings);
    }

    [Fact]
    public void ShouldTakeTheOneWindowsPidWhenNoneIsTheSendersOwn()
    {
        var message = new MessageContract { Name = "JoinGuildServerRpc" };
        FieldContract[] fields = [CreateIntField("guildId"), CreateIntField("chatPID")];
        SentLayout layout = CreateSentLayout(CreateValue(), CreateValue(window: true));

        string? window = WindowReader.FindSenderWindow(message, fields, [layout], []);

        Assert.Equal("chatPID", window);
    }

    [Fact]
    public void ShouldGiveNoWindowWhenTheSendersDisagree()
    {
        var message = new MessageContract { Name = "RemoveSellHardwareServerRpc" };
        FieldContract[] fields = [CreateIntField("storageWindowPID")];

        string? window = WindowReader.FindSenderWindow(
            message,
            fields,
            [CreateSentLayout(CreateValue(window: true)), CreateSentLayout(CreateValue())],
            []
        );

        Assert.Null(window);
    }

    [Fact]
    public void ShouldGiveNoWindowAndWarnForTwoOwnPids()
    {
        var message = new MessageContract { Name = "TwoWindowsServerRpc" };
        FieldContract[] fields = [CreateIntField("windowPID"), CreateIntField("otherPID")];
        SentLayout layout = CreateSentLayout(
            CreateValue(window: true, own: true),
            CreateValue(window: true, own: true)
        );
        var warnings = new List<string>();

        string? window = WindowReader.FindSenderWindow(message, fields, [layout], warnings);

        Assert.Null(window);
        Assert.Single(warnings);
    }
}
