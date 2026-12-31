using System;
using System.Diagnostics;

namespace GreyHackMessageHook
{
    /// <summary>A run's cover time is the difference between <see cref="Measure"/> at its start and end.</summary>
    public sealed class CoverTime
    {
        public static readonly CoverTime Game = new CoverTime(() =>
            Stopwatch.GetTimestamp() * TimeSpan.TicksPerSecond / Stopwatch.Frequency
        );

        private readonly object gate = new object();
        private readonly Func<long> readTicks;
        private long coverTicks;
        private long? coverStartTicks;

        public CoverTime(Func<long> readTicks)
        {
            this.readTicks = readTicks;
        }

        public bool IsCovered
        {
            get
            {
                lock (gate)
                {
                    return coverStartTicks.HasValue;
                }
            }
        }

        public void Update(bool isCovered)
        {
            lock (gate)
            {
                long now = readTicks();
                if (isCovered)
                {
                    coverStartTicks ??= now;
                }
                else if (coverStartTicks is long start)
                {
                    coverTicks += Math.Max(0, now - start);
                    coverStartTicks = null;
                }
            }
        }

        public TimeSpan Measure()
        {
            lock (gate)
            {
                long ticks = coverTicks;
                if (coverStartTicks is long start)
                {
                    ticks += Math.Max(0, readTicks() - start);
                }
                return TimeSpan.FromTicks(ticks);
            }
        }
    }
}
