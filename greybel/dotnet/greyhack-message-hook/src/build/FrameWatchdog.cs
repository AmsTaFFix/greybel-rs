using System;
using System.Diagnostics;
using System.Threading;
using System.Threading.Tasks;
using BepInEx;
#if BEPINEX6
using BepInEx.Unity.Mono;
#endif

namespace GreyHackMessageHook
{
    /// <summary>Build steps stall with the game's main thread.</summary>
    public sealed class FrameWatchdog
    {
        public static readonly FrameWatchdog Game = new FrameWatchdog(
            action => ThreadingHelper.Instance.StartSyncInvoke(action),
            () => Stopwatch.GetTimestamp() * TimeSpan.TicksPerSecond / Stopwatch.Frequency,
            TimeSpan.FromSeconds(30),
            TimeSpan.FromSeconds(1)
        );

        private readonly Action<Action> invokeOnMainThread;
        private readonly Func<long> readTicks;
        private readonly TimeSpan pollInterval;
        private long lastProbeTicks;

        public FrameWatchdog(
            Action<Action> invokeOnMainThread,
            Func<long> readTicks,
            TimeSpan limit,
            TimeSpan pollInterval
        )
        {
            this.invokeOnMainThread = invokeOnMainThread;
            this.readTicks = readTicks;
            this.pollInterval = pollInterval;
            Limit = limit;
            lastProbeTicks = readTicks();
        }

        public TimeSpan Limit { get; }

        public string StallMessage =>
            $"Grey Hack stopped responding: its main thread ran nothing for {Limit.TotalSeconds:0} seconds";

        public async Task WaitForStall(CancellationToken cancellation)
        {
            Interlocked.Exchange(ref lastProbeTicks, readTicks());

            while (!cancellation.IsCancellationRequested)
            {
                invokeOnMainThread(() => Interlocked.Exchange(ref lastProbeTicks, readTicks()));

                try
                {
                    await Task.Delay(pollInterval, cancellation);
                }
                catch (TaskCanceledException)
                {
                    return;
                }

                if (readTicks() - Interlocked.Read(ref lastProbeTicks) > Limit.Ticks)
                {
                    return;
                }
            }
        }

        public async Task<bool> Run(Task step)
        {
            using (var cancellation = new CancellationTokenSource())
            {
                Task stall = WaitForStall(cancellation.Token);
                Task first = await Task.WhenAny(step, stall);

                cancellation.Cancel();

                if (first == step)
                {
                    await step;

                    return true;
                }

                return false;
            }
        }
    }
}
