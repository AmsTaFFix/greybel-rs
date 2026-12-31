using GreyHackTestSupport.Session;

namespace GreyHackTestSupport.Tests.Session;

public class SessionRecordTests
{
    [Fact]
    public void ShouldWriteASessionRecordWithItsHostFirst()
    {
        var record = new SessionRecord(
            7,
            new GameConnection(4100, 4200, "/work/player.log"),
            "hash"
        );

        string json = SchemaJson.Write(SessionRecordCodec.Write, record);

        Assert.Equal(
            "{\"pid\":7,\"connection\":{\"port\":4100,\"testPort\":4200,\"log\":\"/work/player.log\"},\"sourceHash\":\"hash\"}",
            json
        );
    }

    [Fact]
    public void ShouldReadBackASessionRecord()
    {
        var record = new SessionRecord(
            7,
            new GameConnection(4100, 4200, "/work/player.log"),
            "hash"
        );

        SessionRecord? recordFromJson = SchemaJson.Read(
            SchemaJson.Write(SessionRecordCodec.Write, record),
            SessionRecordCodec.Read
        );

        Assert.NotNull(recordFromJson);
        Assert.Equal(7u, recordFromJson.Pid);
        Assert.Equal(4200, recordFromJson.Connection.TestPort);
        Assert.Equal("/work/player.log", recordFromJson.Connection.Log);
        Assert.Equal("hash", recordFromJson.SourceHash);
    }

    [Fact]
    public void ShouldReadNoSessionRecordFromATornFile()
    {
        SessionRecord? recordFromJson = SchemaJson.Read("{\"pid\":7,\"po", SessionRecordCodec.Read);

        Assert.Null(recordFromJson);
    }
}
