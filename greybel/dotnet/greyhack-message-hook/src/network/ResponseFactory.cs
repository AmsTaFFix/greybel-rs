using System.Collections.Generic;
using GreyHackMessageHook.Game;
using GreyHackMessageHook.Payloads;
using GreyHackMessageHook.Protocol.Provider;
using Miniscript;
using Newtonsoft.Json;
using Typeport.Duplex;
using Util;
using static GreyHackMessageHook.Greybel.RuntimeMetadata;
using Roles = GreyHackMessageHook.Protocol.Provider.Roles;

namespace GreyHackMessageHook
{
    public static class ResponseFactory
    {
        public static Message CreatePlayerLoad(PlayerClient playerClient)
        {
            return new PlayerLoadClientRpc(
                Roles.Everyone,
                new byte[0],
                StringCompressor.Zip(
                    JsonConvert.SerializeObject(playerClient.player.pc.GetUsers())
                ),
                StringCompressor.Zip(playerClient.player.pc.GetConfigOS().SerializeObject()),
                StringCompressor.Zip(
                    JsonConvert.SerializeObject(playerClient.player.pc.GetHardware())
                ),
                new byte[0],
                playerClient.player.pc.GetID(),
                "",
                new byte[0],
                false,
                "",
                -1,
                new byte[0],
                StringCompressor.Zip("{}"),
                false
            );
        }

        public static Message CreateContextRuntimeState(
            string id,
            List<ValMap> states,
            List<StackItem> stackTrace
        )
        {
            return new ContextRuntimeStateClientRpc(
                id,
                StringCompressor.Zip(
                    ContextPayloadTable.States.Write(VariableStateMapFactory.Create(states))
                ),
                StringCompressor.Zip(ContextPayloadTable.StackTrace.Write(stackTrace))
            );
        }

        public static Message CreateContextBreakpoint(
            string id,
            string filePath,
            int line,
            List<DebugFrame> frames,
            List<DebugEntry> globals,
            bool breakpoint
        )
        {
            return new ContextBreakpointRpc(
                id,
                filePath,
                line,
                StringCompressor.Zip(ContextPayloadTable.Frames.Write(frames)),
                StringCompressor.Zip(ContextPayloadTable.Entries.Write(globals)),
                breakpoint
            );
        }

        public static Message CreateContextOpenInternalFile(
            string id,
            string filePath,
            string source
        )
        {
            return new ContextOpenInternalFileRpc(id, filePath, StringCompressor.Zip(source));
        }

        public static Message CreateStatus()
        {
            return new StatusRpc(
                true,
                Proxy.GetPlayerClient() != null,
                Networking.IsSinglePlayer(),
                PluginInfo.PLUGIN_VERSION,
                GameVersion.Current
            );
        }

        public static SessionChangeRpc CreateSessionChange()
        {
            return new SessionChangeRpc(
                Proxy.GetPlayerClient() != null,
                Networking.IsSinglePlayer(),
                PluginInfo.PLUGIN_VERSION,
                GameVersion.Current
            );
        }
    }
}
