using System.Threading;
using GreyHackTestSupport.Plugin.Bridge.Fixtures;
using GreyHackTestSupport.Protocol.Provider;

namespace GreyHackTestSupport.Plugin.Bridge.Game;

/// <summary>Simulates macOS drawable waits while the game window is covered.</summary>
internal sealed class FrameDelay : IFixture
{
    private int frameMilliseconds;

    public void Reset()
    {
        Volatile.Write(ref frameMilliseconds, 0);
    }

    public Reply Apply(PaceFramesRpc request)
    {
        Volatile.Write(ref frameMilliseconds, (int)request.FrameMilliseconds);
        return new Reply.Application();
    }

    /// <summary>Unity's main thread.</summary>
    public void Wait()
    {
        int milliseconds = Volatile.Read(ref frameMilliseconds);
        if (milliseconds > 0)
        {
            Thread.Sleep(milliseconds);
        }
    }
}
