using System;
using GreyHackTestSupport.Plugin.Bridge.Game;
using GreyHackTestSupport.Protocol.Provider;

namespace GreyHackTestSupport.Plugin.Bridge.Fixtures;

internal sealed class ClockFixture(NpcFixture npcs) : IFixture
{
    private const int GameRate = 14;

    public void Reset()
    {
        Clock.multTiempo = GameRate;
    }

    public void SetTime(DateTime date)
    {
        GameField.ClockCurrentTime.SetValue(ClockServer.Singleton, date);
    }

    public Reply Stop()
    {
        Clock.multTiempo = 0;
        return new Reply.Application();
    }

    public Reply Advance(AdvanceClockRpc request)
    {
        DateTime later = ClockServer.Singleton.GetDateTime().AddSeconds(request.Seconds);
        SetTime(later);
        npcs.UpdateLateness(later);
        return new Reply.Application();
    }
}
