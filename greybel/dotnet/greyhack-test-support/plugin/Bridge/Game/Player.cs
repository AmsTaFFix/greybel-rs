using System;
using System.Collections.Generic;
using System.Linq;
using GreyHackMessageHook;

namespace GreyHackTestSupport.Plugin.Bridge.Game;

internal sealed class Player
{
    public string User { get; set; } = PlayerFixture.TestUser;

    public PlayerServer Server =>
        PlayerServerEx.Current
        ?? throw new InvalidOperationException("No player server is connected");

    /// <summary>
    /// <c>PlayerServer.GetComputer</c> restores server state from the save on each call, so modifications must be
    /// saved; the client copy lacks a new computer's file system.
    /// </summary>
    public PlayerComputer Computer =>
        Server.GetComputer() ?? throw new InvalidOperationException("The player has no computer");

    public Computer GetLanComputer(string localIp)
    {
        Router playerRouter = Computer.GetMainRouter();
        Router router =
            ServerMap.Singleton.GetRouter(new IP(playerRouter.GetPublicIP()), false)
            ?? playerRouter;

        return router.GetComputer(localIp)
            ?? throw new InvalidOperationException("No computer at " + localIp);
    }

    /// <summary>A router has a world instance and player-computer instances used by scripts.</summary>
    public List<Router> GetRouterInstances(string localIp)
    {
        Computer player = Server.GetComputer();
        Router serverMain = player.GetMainRouter();
        List<Router> mains = new List<Router>
        {
            ServerMap.Singleton.GetRouter(new IP(serverMain.GetPublicIP()), false),
            serverMain,
            player.GetRouter()?.GetMainRouter(),
        };
        List<Router> routers = mains
            .Where(main => main != null)
            .Select(main => localIp == main.GetLocalIP() ? main : main.GetLanRouter(localIp))
            .Where(router => router != null)
            .Distinct()
            .ToList();

        return routers.Count > 0
            ? routers
            : throw new InvalidOperationException("Router not found: " + localIp);
    }
}
