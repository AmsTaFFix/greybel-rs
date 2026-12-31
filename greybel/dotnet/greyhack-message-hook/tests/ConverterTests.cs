using GreyHackMessageHook.Game;
using GreyHackMessageHook.Tests.Support;
using NetworkMessages;
using Typeport.Duplex;
using static GreyHackMessageHook.Tests.Support.ConverterSetup;

namespace GreyHackMessageHook.Tests;

public class ConverterTests
{
    [Fact]
    public void ShouldGiveEveryProtocolMessageItsOwnGameId()
    {
        Exception? error = Record.Exception(() => new GreyHackMessageHook.Protocol.Converter());

        Assert.Null(error);
    }

    [Fact]
    public void ShouldPreserveJsonParameterKinds()
    {
        var inner = new MessageClient(IdClient.SendTerminalWaitingClientRpc, "inner", 42);
        var raw = new RawMessage(15);
        raw.Add(IngenieriaSocial.MailType.Normal);
        raw.Add(new List<string> { "one", "two" });
        raw.Add(inner);
        raw.Add((byte[]?)null);

        MessageServer game = raw.ToGameMessage<MessageServer>();

        Assert.Equal(IngenieriaSocial.MailType.Normal, game.GetParam<IngenieriaSocial.MailType>());
        Assert.Equal(["one", "two"], game.GetParam<List<string>>());
        MessageClient read = game.GetParam<MessageClient>();
        Assert.Equal(IdClient.SendTerminalWaitingClientRpc, read.Method);
        Assert.Equal("inner", read.GetParam<string>());
        Assert.Equal(42, read.GetParam<int>());
        Assert.Null(game.GetParam<byte[]>());
    }

    [Fact]
    public void ShouldDistinguishNullableAndAbsentParameters()
    {
        var remote = new GreyHackMessageHook.Protocol.Provider.UpdateTerminalRemoteClientRpc(
            "user",
            "ip",
            "device",
            false,
            "folder",
            false,
            false,
            7,
            null
        );
        RawMessage remoteRaw = Proxy.Converter.Encode(remote);
        Assert.Equal(9, remoteRaw.ToObject<Newtonsoft.Json.Linq.JObject>()["params"]!.Count());
        var remoteRoundTrip =
            Assert.IsType<GreyHackMessageHook.Protocol.Provider.UpdateTerminalRemoteClientRpc>(
                Proxy.Converter.Decode(remoteRaw, Role.Provider)
            );
        Assert.Null(remoteRoundTrip.MapPosition);

        var mail = new GreyHackMessageHook.Protocol.Provider.PlayerRecibeMailClientRpc(
            "from",
            "subject",
            new byte[0],
            null
        );
        RawMessage mailRaw = Proxy.Converter.Encode(mail);
        Assert.Equal(3, mailRaw.ToObject<Newtonsoft.Json.Linq.JObject>()["params"]!.Count());
        Assert.IsType<GreyHackMessageHook.Protocol.Provider.PlayerRecibeMailClientRpc>(
            Proxy.Converter.Decode(mailRaw, Role.Provider)
        );

        var folders = new GreyHackMessageHook.Protocol.Provider.SendPendingFoldersClientRpc(
            new byte[0],
            null!,
            null
        );
        var foldersRoundTrip =
            Assert.IsType<GreyHackMessageHook.Protocol.Provider.SendPendingFoldersClientRpc>(
                Proxy.Converter.Decode(Proxy.Converter.Encode(folders), Role.Provider)
            );
        Assert.Empty(foldersRoundTrip.ZipEndCopy);
        Assert.Null(foldersRoundTrip.TrashHasItems);
    }

    [Fact]
    public void ShouldRoundTripTheValuesOfAGuiEvent()
    {
        var values = new Dictionary<string, string> { ["name"] = "neo", ["remember"] = "1" };
        var game = new MessageServer(
            IdServer.GuiEventServerRpc,
            7,
            2,
            "login",
            ScriptGui.GuiEventType.Submit,
            values
        );
        RawMessage raw = RawMessage.Parse(Newtonsoft.Json.JsonConvert.SerializeObject(game));

        var guiEvent = Assert.IsType<GreyHackMessageHook.Protocol.Provider.GuiEventServerRpc>(
            Proxy.Converter.Decode(raw, Role.Client)
        );
        MessageServer output = Proxy.Converter.Encode(guiEvent).ToGameMessage<MessageServer>();

        Assert.Equal(GreyHackMessageHook.Protocol.Provider.GuiEventType.Submit, guiEvent.EventType);
        Assert.Equal(values, guiEvent.Values);
        Assert.Equal(7, output.GetParam<int>());
        Assert.Equal(2, output.GetParam<int>());
        Assert.Equal("login", output.GetParam<string>());
        Assert.Equal(ScriptGui.GuiEventType.Submit, output.GetParam<ScriptGui.GuiEventType>());
        Assert.Equal(values, output.GetParam<Dictionary<string, string>>());
    }

    [Fact]
    public void ShouldReadAGuiEventWithoutValuesAsAnEmptyRecord()
    {
        var game = new MessageServer(
            IdServer.GuiEventServerRpc,
            7,
            2,
            null,
            ScriptGui.GuiEventType.Close,
            null
        );
        RawMessage raw = RawMessage.Parse(Newtonsoft.Json.JsonConvert.SerializeObject(game));

        var guiEvent = Assert.IsType<GreyHackMessageHook.Protocol.Provider.GuiEventServerRpc>(
            Proxy.Converter.Decode(raw, Role.Client)
        );

        Assert.Equal("", guiEvent.WidgetId);
        Assert.Empty(guiEvent.Values);
    }

    [Theory]
    [MemberData(nameof(GetMessages), MemberType = typeof(ConverterSetup))]
    public void ShouldWriteEveryMessageAsTheGamesReaderReadsIt(string name)
    {
        MessageType type = MessageTypeTable.GetMessageType(name);
        Typeport.Duplex.Message message = Filler.CreateMessage(type);

        RawMessage raw = Proxy.Converter.Encode(message);
        NetworkMessages.RpcMessage game =
            type.Sender == Role.Client
                ? raw.ToGameMessage<MessageServer>()
                : raw.ToGameMessage<MessageClient>();
        IReadOnlyList<string> read = GameReader.Read(game, type).Select(ValueText.Format).ToList();

        Assert.Equal(MessageTypeTable.GetValues(type, message).Select(ValueText.Format), read);
    }

    [Theory]
    [MemberData(nameof(GetMessages), MemberType = typeof(ConverterSetup))]
    public void ShouldReadEveryMessageBackAsWritten(string name)
    {
        MessageType type = MessageTypeTable.GetMessageType(name);
        Typeport.Duplex.Message message = Filler.CreateMessage(type);

        Typeport.Duplex.Message? roundTrip = Proxy.Converter.Decode(
            Proxy.Converter.Encode(message),
            type.Sender
        );

        Assert.NotNull(roundTrip);
        Assert.Equal(
            MessageTypeTable.GetValues(type, message).Select(ValueText.Format),
            MessageTypeTable.GetValues(type, roundTrip).Select(ValueText.Format)
        );
    }
}
