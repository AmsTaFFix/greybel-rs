using System;
using System.Linq;
using GreyHackTestSupport.Plugin.Bridge.Game;
using GreyHackTestSupport.Protocol.Provider;

namespace GreyHackTestSupport.Plugin.Bridge.Fixtures;

internal sealed class TrafficFixture(Player player, ClockFixture clock) : IFixture
{
    public string AccidentAt { get; private set; }

    public string AccidentDriver { get; private set; }

    public void Reset()
    {
        AccidentAt = null;
        AccidentDriver = null;
    }

    public Reply Create()
    {
        Router router = player.Computer.GetMainRouter();
        NetworkLan lan = router.GetNetworkLan();
        // A router loaded from the database has `adminInfo` as a copy of the `npcInfos` entry.
        string adminId = lan.GetAdminNpcInfo()?.GetID();
        NpcInfo driver = lan.GetNpcInfos()
            .Values.First(npc =>
                !string.IsNullOrEmpty(npc.GetLicensePlate())
                && npc.GetID() != adminId
                && !IsFixtureWorkstation(router, npc)
            );
        DateTime date = ClockServer.Singleton.GetDateTime().Date;
        if (date.DayOfWeek == DayOfWeek.Saturday)
        {
            date = date.AddDays(2);
        }
        else if (date.DayOfWeek == DayOfWeek.Sunday)
        {
            date = date.AddDays(1);
        }
        date = date.Add(driver.schedule.GetActivityTimeStart(Activity.ViajeTrabajo)).AddMinutes(1);
        clock.SetTime(date);
        clock.Stop();
        EndCooldown();
        router.UnlockOverrideSetting();
        return new Reply.TrafficReady(new TrafficReadyReply(driver.GetLicensePlate()));
    }

    /// <summary>Requires prior use of the police network override.</summary>
    public Reply RunAccident(TrafficAccidentRpc request)
    {
        PlayerServer server = player.Server;
        AccidentAt = ClockServer.Singleton.GetFechaCompleta();
        AccidentDriver = request.User;
        server.playerHelper.SetNpcInfoCar(request.User, request.PublicIp, request.PoliceIp);
        server.playerHelper.EnableCarAccidentServerRpc();
        if (!player.Computer.GetMainRouter().GetConfigOS().IsOverrideUsed())
        {
            throw new InvalidOperationException(
                "The game didn't use the override for the accident"
            );
        }
        return new Reply.Application();
    }

    public Reply ResetCooldown()
    {
        EndCooldown();
        clock.SetTime(ClockServer.Singleton.GetDateTime().AddDays(2));
        return new Reply.Application();
    }

    private static bool IsFixtureWorkstation(Router router, NpcInfo npc)
    {
        string localIp = npc.GetLocalIP();
        Computer computer = string.IsNullOrEmpty(localIp) ? null : router.GetComputer(localIp);
        return computer != null && computer.GetConfigOS().puertos.ExistePuertoExterno(10022);
    }

    private void EndCooldown()
    {
        PlayerServer server = player.Server;
        DateTime past = DateTime.Now.AddDays(-1);
        Database.Singleton.SyncTLCooldown(server.GetPlayerID(), past);
        GameField.TrafficCooldown.SetValue(server.playerHelper, past);
    }
}
