using System;
using GreyHackMessageHook.Protocol.Provider;
using Typeport.Duplex;

namespace GreyHackMessageHook
{
    /// <summary>
    /// The game can call <c>PlayerClient.Disconnect</c> twice, and switching between single player and multiplayer
    /// requires a return to the BIOS; only a change in player presence publishes <c>SessionChangeRpc</c>.
    /// </summary>
    public sealed class SessionChangeReporter
    {
        private readonly Action<Message> publish;
        private bool hasPlayerClient;

        public SessionChangeReporter(Action<Message> publish)
        {
            this.publish = publish;
        }

        public void Report(SessionChangeRpc change)
        {
            if (change.HasPlayerClient == hasPlayerClient)
            {
                return;
            }
            hasPlayerClient = change.HasPlayerClient;
            publish(change);
        }
    }
}
