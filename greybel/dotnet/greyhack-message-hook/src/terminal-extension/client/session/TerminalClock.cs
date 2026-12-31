using System;
using System.Diagnostics;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>The clock of transactions and of the times in snapshots, shared by every terminal.</summary>
    public static class TerminalClock
    {
        private static readonly Stopwatch Watch = Stopwatch.StartNew();

        public static TimeSpan Now => Watch.Elapsed;

        /// <summary>Milliseconds since the hook started, wrapping at 2^32, as snapshots carry them.</summary>
        public static uint Milliseconds => unchecked((uint)Watch.ElapsedMilliseconds);
    }
}
