using System.Collections.Generic;
using System.Linq;
using GreyHackMessageHook.Payloads;

namespace GreyHackMessageHook.Greybel
{
    /// <summary>
    /// Mappings are <c>[first, last, source, line]</c>: built lines <c>first..last</c> map to one-based lines
    /// <c>line..</c> in <c>Sources[source]</c>.
    /// </summary>
    public class SourceMap
    {
        public readonly List<string> Sources;

        public readonly List<int[]> Mappings;

        private SourceMap(LineMap map)
        {
            Sources = new List<string>(map.Sources);
            Mappings = map
                .Mappings.Where(mapping => mapping.Count == 4)
                .Select(mapping => mapping.Select(number => (int)number).ToArray())
                .ToList();
        }

        public static SourceMap CreateFromLineMap(LineMap map)
        {
            SourceMap sourceMap = new SourceMap(map);

            return sourceMap.Mappings.Count == 0 ? null : sourceMap;
        }

        public bool TryLocate(int line, out string source, out int sourceLine)
        {
            int low = 0;
            int high = Mappings.Count - 1;

            while (low <= high)
            {
                int middle = (low + high) / 2;
                int[] mapping = Mappings[middle];

                if (line < mapping[0])
                {
                    high = middle - 1;
                }
                else if (line > mapping[1])
                {
                    low = middle + 1;
                }
                else if (mapping[2] >= 0 && mapping[2] < Sources.Count)
                {
                    source = Sources[mapping[2]];
                    sourceLine = mapping[3] + (line - mapping[0]);
                    return true;
                }
                else
                {
                    break;
                }
            }

            source = null;
            sourceLine = line;
            return false;
        }
    }

    public class ProgramBinary
    {
        public readonly SourceMap SourceMap;

        public readonly bool StrictMode;

        public ProgramBinary(SourceMap sourceMap, bool strictMode)
        {
            SourceMap = sourceMap;
            StrictMode = strictMode;
        }
    }

    /// <summary>
    /// Lets error lines of game-compiled binaries, including self-launches, be attributed to their original files.
    /// </summary>
    public static class ProgramBinaryTable
    {
        private static readonly Dictionary<string, ProgramBinary> binaries =
            new Dictionary<string, ProgramBinary>();

        public static void Register(string code, ProgramBinary binary)
        {
            if (string.IsNullOrEmpty(code))
            {
                return;
            }

            lock (binaries)
            {
                binaries[code] = binary;
            }
        }

        public static void Unregister(string code)
        {
            lock (binaries)
            {
                binaries.Remove(code);
            }
        }

        /// <summary>The game prefixes launched binary code with the program <c>params</c> on its first line.</summary>
        public static ProgramBinary Find(string source)
        {
            if (source == null)
            {
                return null;
            }

            lock (binaries)
            {
                foreach (KeyValuePair<string, ProgramBinary> entry in binaries)
                {
                    if (source.EndsWith(entry.Key, System.StringComparison.Ordinal))
                    {
                        return entry.Value;
                    }
                }
            }

            return null;
        }
    }
}
