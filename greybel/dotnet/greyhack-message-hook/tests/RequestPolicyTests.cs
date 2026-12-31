using GreyHackMessageHook.Protocol;
using GreyHackMessageHook.Protocol.Provider;
using Typeport.Duplex;
using Typeport.Typedef.Core.Tags;

namespace GreyHackMessageHook.Tests;

public class RequestPolicyTests
{
    private static readonly CreateContextRpc Context = new CreateContextRpc(
        "context-1",
        "/main.src",
        "/",
        "main",
        [],
        [],
        [],
        false,
        false,
        []
    );

    [Fact]
    public void ShouldClassifyEveryGreybelRequest()
    {
        var requests = GreyHack
            .Definition.Messages.SelectMany(messages => messages)
            .Where(message =>
                message.Sender == HealthCheckRpc.MessageType.Sender
                && Tag.Find(message.Tags, Converter.PluginMessageIdTag) != null
            )
            .Select(message => message.Name);
        var requestTypes = RequestPolicy.GetRequestTypes().Select(message => message.Name);

        Assert.Empty(requests.Except(requestTypes));
    }

    [Fact]
    public void ShouldRefuseServerRequestsOutsideSinglePlayer()
    {
        Assert.Null(RequestPolicy.FindRefusalReason(Context, true, GameMode.SinglePlayer));
        Assert.Equal(
            RequestPolicy.MultiplayerReason,
            RequestPolicy.FindRefusalReason(Context, true, GameMode.Multiplayer)
        );
        Assert.Equal(
            RequestPolicy.NoGameReason,
            RequestPolicy.FindRefusalReason(Context, true, GameMode.None)
        );
    }

    [Fact]
    public void ShouldAllowDeploySessionsInMultiplayerButNotWithoutAGame()
    {
        var session = new DeploySessionRpc("session-1", [], [], null);
        var input = new DeployInputRpc("session-1", []);

        Assert.Null(RequestPolicy.FindRefusalReason(session, true, GameMode.Multiplayer));
        Assert.Null(RequestPolicy.FindRefusalReason(input, true, GameMode.Multiplayer));
        Assert.Equal(
            RequestPolicy.NoGameReason,
            RequestPolicy.FindRefusalReason(session, true, GameMode.None)
        );
        Assert.Equal("session-1", RequestPolicy.CreateRefusal(session, "reason").Key);
        Assert.Null(RequestPolicy.FindRefusalReason(new HealthCheckRpc(), true, GameMode.None));
    }

    [Fact]
    public void ShouldRefuseOnlyInternalBashCommandsInMultiplayer()
    {
        var terminal = new PrepareCommandServerRpc("/root", [], "root", 3, 0, false);
        var internalBash = new PrepareCommandServerRpc(
            "/root",
            [],
            "root",
            RequestPolicy.InternalBashPid,
            0,
            false
        );

        Assert.Null(RequestPolicy.FindRefusalReason(terminal, false, GameMode.Multiplayer));
        Assert.Equal(
            RequestPolicy.MultiplayerReason,
            RequestPolicy.FindRefusalReason(internalBash, false, GameMode.Multiplayer)
        );
    }

    [Fact]
    public void ShouldRefuseAnUnknownGreybelRequest()
    {
        Assert.Equal(
            RequestPolicy.UnknownRequestReason,
            RequestPolicy.FindRefusalReason(new InvalidAction(), true, GameMode.SinglePlayer)
        );
    }

    [Fact]
    public void ShouldNameRefusalRequestAndKey()
    {
        RequestRefusalRpc refusal = RequestPolicy.CreateRefusal(Context, "reason");

        Assert.Equal((int)CreateContextRpc.MessageType.Id, refusal.Request);
        Assert.Equal("context-1", refusal.Key);
        Assert.Equal("reason", refusal.Reason);
    }
}
