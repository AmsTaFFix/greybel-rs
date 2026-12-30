using System.IO.Compression;
using GreyHackMessageHook.TerminalExtension;
using Newtonsoft.Json.Linq;

namespace GreyHackMessageHook.Tests.Support;

/// <summary>An image batch as <c>greybel pack</c> 1.0.0 to 1.0.3 wrote it.</summary>
internal static class PackedImage
{
    public static void AssertError(string error, int commandCount, byte[] bytes)
    {
        List<CommandBatch.Result> results = Read(1, bytes);

        Assert.Equal(commandCount + 1, results.Count);
        Assert.Equal(commandCount, results.Count(result => result.Command != null));
        Assert.Equal(
            "the compressed batch isn't valid binary data: " + error,
            results[^1].Error!.Message
        );
    }

    public static byte[] Create(byte count, params byte[] pixels)
    {
        return new byte[] { count, 15, 1, 0xac, 0x02, 3, 1 }
            .Concat(BitConverter.GetBytes(1.5))
            .Concat(BitConverter.GetBytes(-2.0))
            .Concat(pixels)
            .ToArray();
    }

    public static List<CommandBatch.Result> Read(int count, byte[] bytes)
    {
        using var output = new MemoryStream();
        using (var deflate = new DeflateStream(output, CompressionLevel.Optimal, true))
        {
            deflate.Write(bytes);
        }
        byte[] deflateStream = output.ToArray();
        var fixture = new JObject
        {
            ["body"] = $"0,0,1,{count},{deflateStream.Length}||",
            ["packed"] = new JArray(deflateStream.Select(value => (int)value)),
        };
        return CommandBatch.ReadCommands(CommandLine.Create(fixture))!;
    }
}
