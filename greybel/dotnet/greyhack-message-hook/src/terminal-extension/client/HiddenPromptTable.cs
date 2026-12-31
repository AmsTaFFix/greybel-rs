using System.Collections.Concurrent;
using GreyHackMessageHook.Game;
using GreyHackMessageHook.Protocol.Provider;
using NetworkMessages;

namespace GreyHackMessageHook.TerminalExtension
{
    public delegate void HiddenPromptHandler(string line);

    /// <summary>Routes deploy request prompts away from the game and suppresses terminal typing while a handler is registered.</summary>
    public static class HiddenPromptTable
    {
        private static readonly ConcurrentDictionary<int, HiddenPromptHandler> Handlers =
            new ConcurrentDictionary<int, HiddenPromptHandler>();

        public static void Register(int pid, HiddenPromptHandler handler)
        {
            Handlers[pid] = handler;
        }

        public static void Remove(int pid)
        {
            Handlers.TryRemove(pid, out _);
        }

        public static bool HasTerminal(int pid)
        {
            return Handlers.ContainsKey(pid);
        }

        /// <summary>On the network reader thread; returns false for prompts without a request line.</summary>
        public static bool Process(InputSentClientRpc input)
        {
            if (!Handlers.TryGetValue(input.WindowPid, out HiddenPromptHandler handler))
            {
                return false;
            }
            string line = CommandBatch.FindPromptLine(StringCompressor.Unzip(input.ZipOutput));
            if (line == null)
            {
                return false;
            }
            handler(line);
            return true;
        }

        public static void SendInput(int pid, string text)
        {
            Proxy
                .GetPlayerClient()
                ?.SendData(
                    new MessageServer(IdServer.InputUserServerRpc, StringCompressor.Zip(text), pid)
                );
        }
    }
}
