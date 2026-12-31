using GreyHackMessageHook;
using GreyHackTestSupport.Plugin.Bridge.Connection;
using GreyHackTestSupport.Plugin.Bridge.Fixtures;
using GreyHackTestSupport.Protocol.Provider;

namespace GreyHackTestSupport.Plugin.Bridge.Game;

internal sealed class WindowCover(MainThread main) : IFixture
{
    public void Reset()
    {
        main.Post(() => WindowCoverWatch.Simulate(null));
    }

    /// <summary>Unity's main thread.</summary>
    public Reply Apply(CoverWindowRpc request)
    {
        WindowCoverWatch.Simulate(request.IsCovered ? true : null);
        return new Reply.Application();
    }
}
