#nullable enable
namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// The schema minor of a program's responses and snapshots: the header minor of its last request line that the
    /// terminal reads, as the program's codec reads only its own minor. Any thread.
    /// </summary>
    public sealed class ResponseMinor
    {
        private readonly ushort newest;
        private volatile int minor;

        /// <summary>For a terminal that reads lines up to minor <paramref name="newest"/>; until a request line, responses use it.</summary>
        public ResponseMinor(ushort newest)
        {
            this.newest = newest;
            minor = newest;
        }

        public ushort Minor => (ushort)minor;

        /// <summary>A line of a newer minor than the terminal reads retains the previous minor.</summary>
        public void ReadLine(string line)
        {
            if (CommandBatch.TryReadMinor(line, out ushort lineMinor) && lineMinor <= newest)
            {
                minor = lineMinor;
            }
        }

        public void Reset()
        {
            minor = newest;
        }
    }
}
