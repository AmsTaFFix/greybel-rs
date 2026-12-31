using System.Collections.Generic;
using System.Globalization;
using GreyHackMessageHook.Deploy;
using GreyHackMessageHook.TerminalExtension;
using Typeport.Typecast.Binary.Errors;
using Typeport.Typecast.Termbase;
using Typeport.Typecast.Termbase.Read;

namespace GreyHackMessageHook
{
    public static class DeployPrint
    {
        /// <summary>The newest minor of schemas/deploy, as greybel-deploy's <c>DeployLine::SCHEMA_MINOR</c>.</summary>
        public const ushort Minor = 0;

        public static string Split(string text, List<string> progressLines)
        {
            var visibleLines = new List<string>();
            foreach (string line in text.Split('\n'))
            {
                if (line.StartsWith(CommandBatch.Prefix, System.StringComparison.Ordinal))
                {
                    progressLines.Add(line);
                }
                else
                {
                    visibleLines.Add(line);
                }
            }
            return visibleLines.Count == 0 ? null : string.Join("\n", visibleLines);
        }

        /// <summary>Uses schemas/deploy framing.</summary>
        public static List<Progress> ReadProgress(string line)
        {
            var steps = new List<Progress>();
            if (
                !line.StartsWith(CommandBatch.Prefix, System.StringComparison.Ordinal)
                || line.Length <= CommandBatch.Prefix.Length
                || line[line.Length - 1] != CommandBatch.Suffix
            )
            {
                return steps;
            }
            string body = line.Substring(
                CommandBatch.Prefix.Length,
                line.Length - CommandBatch.Prefix.Length - 1
            );
            string[] parts = body.Split(new[] { '|' }, 3);
            if (parts.Length != 3)
            {
                return steps;
            }
            string[] header = parts[0].Split(',');
            if (
                header.Length != 3
                || !ushort.TryParse(
                    header[0],
                    NumberStyles.None,
                    CultureInfo.InvariantCulture,
                    out ushort minor
                )
                || minor > Minor
                || header[1] != "0"
                || !int.TryParse(
                    header[2],
                    NumberStyles.None,
                    CultureInfo.InvariantCulture,
                    out int count
                )
            )
            {
                return steps;
            }
            var reader = new TermbaseReader(parts[1], parts[2]) { Minor = minor };
            try
            {
                for (int index = 0; index < count; index++)
                {
                    steps.Add(ProgressCodec.Read(reader));
                }
            }
            catch (DecodeException)
            {
                steps.Clear();
            }
            catch (FieldException)
            {
                steps.Clear();
            }
            return steps;
        }
    }
}
