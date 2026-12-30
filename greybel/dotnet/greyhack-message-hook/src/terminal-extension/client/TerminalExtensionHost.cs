using System.Collections.Concurrent;
using System.Collections.Generic;
using System.Diagnostics;
using BepInEx;
using GreyHackMessageHook.Game;
using GreyHackMessageHook.Protocol.Provider;
using NetworkMessages;
#if BEPINEX6
using BepInEx.Unity.Mono;
#endif

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// The terminal extension's sessions by terminal pid, and the network reader thread's entry points, which pass
    /// prints, request prompts and input keys to them on Unity's main thread. A pid gets a session with its first
    /// command line or request; from then on the session shows all of its prints, so text and commands retain their
    /// order.
    /// </summary>
    public static class TerminalExtensionHost
    {
        private const int OutputTruncationLength = 160000;

        private static readonly ConcurrentDictionary<int, TerminalSession> Sessions =
            new ConcurrentDictionary<int, TerminalSession>();
        private static readonly TerminalFeatureTable FeatureTable = new TerminalFeatureTable(
            IsFeatureEnabled
        );

        /// <summary>A disabled program uses the vanilla terminal, including its registration prompt and command lines.</summary>
        private static bool IsFeatureEnabled(int pid)
        {
            return Plugin.IsFeatureEnabled(FeatureSet.TerminalExtension)
                && (ContextRegistry.GetContextByPid(pid)?.HasTerminalExtension ?? true);
        }

        /// <summary>On the network reader thread.</summary>
        public static bool ProcessPrint(PrintSentClientRpc print, PlayerClient playerClient)
        {
            int pid = print.WindowPid;
            if (!FeatureTable.IsEnabled(pid))
            {
                return false;
            }
            ContextTerminal context = ContextRegistry.GetContextByPid(pid)?.Terminal;
            bool measure = context != null && context.HasCapture();
            TerminalPrint terminalPrint = TerminalPrint.Read(print);
            string remainder = ResponseRejectionFilter.Remove(terminalPrint.Text);
            if (remainder != null)
            {
                ShowRemainder(print, playerClient, remainder);
                return true;
            }
            long decodeStart = measure ? Stopwatch.GetTimestamp() : 0;
            bool hasSession = Sessions.TryGetValue(pid, out TerminalSession session);
            if (!hasSession && !TerminalOutput.HasCommandLine(terminalPrint.Text))
            {
                return false;
            }

            TerminalOutput output = terminalPrint.GetOutput(measure);
            if (!hasSession && !output.HasCommandLines)
            {
                return false;
            }
            if (!hasSession)
            {
                session = Sessions.GetOrAdd(pid, _ => CreateSession(pid, playerClient));
            }

            long decodeMicroseconds = measure
                ? (Stopwatch.GetTimestamp() - decodeStart) * 1000000L / Stopwatch.Frequency
                : 0;
            bool replace = print.ReplaceText;
            bool hasTruncation = terminalPrint.Text.Length >= OutputTruncationLength;
            ThreadingHelper.Instance.StartSyncInvoke(() =>
                session.QueueOutput(output, replace, measure, decodeMicroseconds, hasTruncation)
            );
            return true;
        }

        /// <summary>On the network reader thread; prompts without a request end snapshot capture.</summary>
        public static bool ProcessPrompt(InputSentClientRpc input, PlayerClient playerClient)
        {
            int pid = input.WindowPid;
            if (!FeatureTable.IsEnabled(pid))
            {
                return false;
            }
            string line = CommandBatch.FindPromptLine(StringCompressor.Unzip(input.ZipOutput));
            if (line == null)
            {
                EndRegistration(pid);
                return false;
            }

            TerminalSession session = Sessions.GetOrAdd(pid, _ => CreateSession(pid, playerClient));
            session.OpenRequest();
            ThreadingHelper.Instance.StartSyncInvoke(() => session.QueueRequest(line));
            return true;
        }

        /// <summary>
        /// On the network thread, which records the key at once: Unity's frames can be seconds apart while the game's
        /// window is behind other windows.
        /// </summary>
        public static bool ProcessInputKey(int pid, string text)
        {
            TerminalSession session = FindSession(pid);
            if (session == null || !session.HasInputCapture())
            {
                return false;
            }
            session.Keyboard.ReadInputKey(text, TerminalClock.Milliseconds);
            return true;
        }

        public static bool ProcessInputKeys(int pid, TerminalKeysRpc keys)
        {
            TerminalSession session = FindSession(pid);
            if (session == null || !session.HasInputCapture())
            {
                return false;
            }
            if (keys.HasKeyState)
            {
                session.Keyboard.ReadInputKeys(
                    keys.Presses,
                    keys.ActiveKeys,
                    keys.RepeatKeys,
                    TerminalClock.Milliseconds,
                    keys.ReleaseDelays
                );
            }
            else if (keys.HasPollInput)
            {
                session.Keyboard.ReadInputKey(keys.PollInput, TerminalClock.Milliseconds);
            }
            return true;
        }

        /// <summary>Any thread.</summary>
        public static void EndRegistration(int pid)
        {
            TerminalSession session = FindSession(pid);
            if (session == null)
            {
                return;
            }
            session.StopSnapshots();
            ThreadingHelper.Instance.StartSyncInvoke(session.QueueEndRegistration);
        }

        /// <summary>Clear the scene on return to bash so the next program starts with no allocated scene memory.</summary>
        public static void EndProgram(int pid)
        {
            TerminalSession session = FindSession(pid);
            if (session == null)
            {
                return;
            }
            session.StopSnapshots();
            ThreadingHelper.Instance.StartSyncInvoke(session.QueueEndProgram);
        }

        public static void ProcessClear(int pid)
        {
            if (!Sessions.ContainsKey(pid))
            {
                return;
            }
            ThreadingHelper.Instance.StartSyncInvoke(() => FindSession(pid)?.ClearLines());
        }

        public static TerminalSession FindSession(int pid)
        {
            return Sessions.TryGetValue(pid, out TerminalSession session) ? session : null;
        }

        public static bool HasSession(int pid)
        {
            return Sessions.ContainsKey(pid);
        }

        public static void Remove(int pid)
        {
            FeatureTable.Remove(pid);
            if (Sessions.TryRemove(pid, out TerminalSession session))
            {
                session.Dispose();
            }
        }

        public static void Clear()
        {
            FeatureTable.Clear();
            foreach (int pid in Sessions.Keys)
            {
                Remove(pid);
            }
        }

        private static void ShowRemainder(
            PrintSentClientRpc print,
            PlayerClient playerClient,
            string remainder
        )
        {
            if (remainder.Length == 0)
            {
                return;
            }
            byte[] zipOutput = StringCompressor.Zip(remainder);
            if (
                ProcessPrint(
                    new PrintSentClientRpc(zipOutput, print.ReplaceText, print.WindowPid),
                    playerClient
                )
            )
            {
                return;
            }
            ThreadingHelper.Instance.StartSyncInvoke(() =>
                GamePrint.Show(playerClient, zipOutput, print.ReplaceText, print.WindowPid)
            );
        }

        private static TerminalSession CreateSession(int pid, PlayerClient playerClient)
        {
            return new TerminalSession(
                pid,
                () =>
                {
                    var terminal = playerClient.player.GetVentana(pid) as Terminal;
                    ContextTerminal context = ContextRegistry.GetContextByPid(pid)?.Terminal;
                    var displays = new List<ITerminalDisplay>(2);
                    if (terminal != null || context == null)
                    {
                        displays.Add(
                            new PlayerTerminal(pid, playerClient, terminal, () => Remove(pid))
                        );
                    }
                    if (context != null)
                    {
                        displays.Add(context);
                    }
                    return displays;
                }
            );
        }
    }
}
