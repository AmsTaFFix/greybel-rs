using GreyHackTestSupport.Session;

namespace GreyHackTestSupport.Tests.Game;

public class GameConnectionTests
{
    [Fact]
    public void ShouldWriteTheJsonTheTestsRead()
    {
        var connection = new GameConnection(4100, 4200, "/work/player.log");

        string json = SchemaJson.Write(GameConnectionCodec.Write, connection);

        Assert.Equal("{\"port\":4100,\"testPort\":4200,\"log\":\"/work/player.log\"}", json);
    }

    [Fact]
    public void ShouldWriteTheProxyJsonTheTestsRead()
    {
        string json = SchemaJson.Write(ProxyConnectionCodec.Write, new ProxyConnection(4100));

        Assert.Equal("{\"port\":4100}", json);
    }
}
