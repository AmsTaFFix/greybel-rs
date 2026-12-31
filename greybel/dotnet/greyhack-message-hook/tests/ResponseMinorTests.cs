using GreyHackMessageHook.TerminalExtension;

namespace GreyHackMessageHook.Tests;

public class ResponseMinorTests
{
    [Fact]
    public void ShouldRespondAtTheMinorOfTheProgramsLastRequestLine()
    {
        var minor = new ResponseMinor(1);
        var response = new Response.Size(1, 2, 3);

        Assert.Equal(1, minor.Minor);

        minor.ReadLine(CreateHello(0));
        Assert.Equal(0, minor.Minor);
        Assert.Equal(
            CommandBatch.Prefix + "0,0,1|0,1,2,3|" + CommandBatch.Suffix,
            CommandBatch.WriteResponse(response, minor.Minor)
        );

        foreach (
            string line in new[]
            {
                CreateHello(2),
                "text",
                CommandBatch.Prefix + "x,0,1||" + CommandBatch.Suffix,
            }
        )
        {
            minor.ReadLine(line);
            Assert.Equal(0, minor.Minor);
        }

        minor.ReadLine(CreateHello(1));
        Assert.Equal(1, minor.Minor);
        Assert.StartsWith(
            CommandBatch.Prefix + "1,0,1|",
            CommandBatch.WriteResponse(response, minor.Minor)
        );

        minor.ReadLine(CreateHello(0));
        minor.Reset();
        Assert.Equal(1, minor.Minor);
    }

    [Fact]
    public void ShouldReadTheMinorOfALineHeader()
    {
        Assert.True(CommandBatch.TryReadMinor(CreateHello(7), out ushort minor));
        Assert.Equal(7, minor);
        Assert.False(CommandBatch.TryReadMinor("text", out _));
        Assert.False(
            CommandBatch.TryReadMinor(CommandBatch.Prefix + ",0,1||" + CommandBatch.Suffix, out _)
        );
        Assert.False(
            CommandBatch.TryReadMinor(
                CommandBatch.Prefix + "70000,0,1||" + CommandBatch.Suffix,
                out _
            )
        );
    }

    private static string CreateHello(int minor) =>
        CommandBatch.Prefix + minor + ",0,1|0,1,1|" + CommandBatch.Suffix;
}
