using System;

namespace GreyHackMessageHook
{
    /// <summary>
    /// Guards code that reaches the game's server objects, which exist in the player's process only in
    /// single-player; a request that gets past <see cref="RequestPolicy"/> still can't reach them in multiplayer.
    /// </summary>
    public static class ServerAccess
    {
        public static GameMode ReadMode()
        {
            if (Proxy.GetPlayerClient() == null)
            {
                return GameMode.None;
            }

            return Util.Networking.IsSinglePlayer() ? GameMode.SinglePlayer : GameMode.Multiplayer;
        }

        public static void Require()
        {
            switch (ReadMode())
            {
                case GameMode.None:
                    throw new ModeRefusal(RequestPolicy.NoGameReason);
                case GameMode.Multiplayer:
                    throw new ModeRefusal(RequestPolicy.MultiplayerReason);
            }
        }
    }

    public sealed class ModeRefusal : Exception
    {
        public ModeRefusal(string reason)
            : base(reason) { }
    }
}
