using GreyHackMessageHook.TerminalExtension;
using Newtonsoft.Json.Linq;

namespace GreyHackMessageHook.Tests.Support;

internal static class CommandLine
{
    /// <summary>The line of a fixture's <c>body</c>, with its <c>packed</c> bytes appended 15 bits per unit.</summary>
    public static string Create(JObject fixture)
    {
        var buffer = new System.Text.StringBuilder();
        int bits = 0;
        int length = 0;
        foreach (byte value in fixture["packed"]?.Values<byte>() ?? Enumerable.Empty<byte>())
        {
            bits |= value << length;
            length += 8;
            if (length >= 15)
            {
                buffer.Append((char)(0x4000 + (bits & 0x7fff)));
                bits >>= 15;
                length -= 15;
            }
        }
        if (length > 0)
        {
            buffer.Append((char)(0x4000 + bits));
        }
        return CommandBatch.Prefix + fixture.Value<string>("body") + buffer + CommandBatch.Suffix;
    }
}
