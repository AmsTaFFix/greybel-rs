namespace GreyHackMessageHook
{
    /// <summary>
    /// Limits image rendering to a fifth of the game's main thread and the resulting slowdown to a quarter. Timestamps
    /// are <c>Stopwatch</c> ticks.
    /// </summary>
    public sealed class FrameImageSchedule
    {
        private const long GapFactor = 4;

        private long nextTimestamp;

        /// <summary>
        /// The first image initializes terminal resources reused by later images, so it does not delay the next image.
        /// </summary>
        private bool isWarm;

        public void Start()
        {
            nextTimestamp = 0;
        }

        public bool IsDue(long timestamp)
        {
            return timestamp >= nextTimestamp;
        }

        public void ReportNewTerminal()
        {
            isWarm = false;
        }

        public void ReportImage(long start, long end)
        {
            if (isWarm)
            {
                nextTimestamp = end + (end - start) * GapFactor;
            }
            isWarm = true;
        }
    }
}
