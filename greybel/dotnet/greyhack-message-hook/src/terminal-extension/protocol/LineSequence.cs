namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// Tracks command-line sequence numbers from <c>Hello</c> until registration ends. Mirrors Rust's LineSequence and
    /// tests/fixtures/commands.json.
    /// </summary>
    public sealed class LineSequence
    {
        private uint? nextSequence;

        public void Start()
        {
            nextSequence = 1;
        }

        public void End()
        {
            nextSequence = null;
        }

        /// <summary>
        /// Returns the count of missing lines before <paramref name="sequence"/> and advances to its successor; 0 is
        /// unnumbered. A lower sequence counts as one missing line because ordered delivery cannot produce it.
        /// </summary>
        public uint Read(uint sequence)
        {
            if (!nextSequence.HasValue || sequence == 0)
            {
                return 0;
            }
            uint currentSequence = nextSequence.Value;
            nextSequence = sequence == uint.MaxValue ? uint.MaxValue : sequence + 1;
            return sequence >= currentSequence ? sequence - currentSequence : 1;
        }
    }
}
