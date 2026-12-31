using System.Collections;
using System.Collections.Generic;
using GreyHackMessageHook.Game;
using HarmonyLib;
using TerminalPoolSystem;
using UnityEngine;

namespace GreyHackMessageHook.TerminalExtension
{
    [HarmonyPatch]
    public static class TerminalExtensionPatch
    {
        private delegate bool PollInputReader(Event currentEvent, out string pollInput);

        private static readonly PollInputReader ReadPollInput =
            AccessTools.MethodDelegate<PollInputReader>(
                AccessTools.Method(typeof(Terminal), "GetPollInput")
            );

        [HarmonyPrefix]
        [HarmonyPatch(typeof(Terminal), "OnGUI")]
        /// <summary>
        /// While a program registered with <c>Hello</c> or a request waits for its response, the player's keys go into snapshots:
        /// the game handles no key event, so nothing is typed into the terminal's line, Enter included, except Ctrl+C,
        /// which still ends the program. A prompt without a request ends the registration, so its typing reaches the
        /// game.
        /// </summary>
        private static bool OnGui(
            Terminal __instance,
            bool ___inicializado,
            bool ___inputDisabled,
            bool ___pendingInputScript,
            TerminalListAdapter ___listAdapter
        )
        {
            int pid = __instance.GetPID();
            if (HiddenPromptTable.HasTerminal(pid))
            {
                return DropKeyEvent();
            }
            TerminalSession session = TerminalExtensionHost.FindSession(pid);
            if (
                ___pendingInputScript
                || session == null
                || !session.HasInputCapture()
                || !___inicializado
                || ___inputDisabled
                || !___listAdapter.IsFocus()
            )
            {
                return true;
            }

            Event current = Event.current;
            if (current.type == EventType.KeyDown)
            {
                if (current.control && current.keyCode == KeyCode.C)
                {
                    session.CancelRequests();
                    return true;
                }
                session.Keyboard.ReadKeyDown(
                    (int)current.keyCode,
                    ReadPollInput(current, out string text) ? text : null,
                    TerminalClock.Milliseconds
                );
                current.Use();
                return false;
            }
            if (current.type == EventType.KeyUp)
            {
                session.Keyboard.ReadKeyUp((int)current.keyCode);
                current.Use();
                return false;
            }
            return true;
        }

        /// <summary>
        /// The deploy script's terminal takes no typing, so a player's key can't become the input of its prompts;
        /// Ctrl+C still ends the script.
        /// </summary>
        private static bool DropKeyEvent()
        {
            Event current = Event.current;
            if (current.type != EventType.KeyDown && current.type != EventType.KeyUp)
            {
                return true;
            }
            if (current.control && current.keyCode == KeyCode.C)
            {
                return true;
            }
            current.Use();
            return false;
        }

        [HarmonyPrefix]
        [HarmonyPatch(typeof(Terminal), "UpdatePollInput")]
        /// <summary>
        /// While typing is blocked the poll input goes into snapshots instead of the server, where it would become the
        /// text of a request's prompt.
        /// </summary>
        private static bool UpdatePollInput(Terminal __instance, string newPollInput)
        {
            TerminalSession session = TerminalExtensionHost.FindSession(__instance.GetPID());
            if (session == null || !session.HasInputCapture())
            {
                return true;
            }
            session.Keyboard.ReadInputKey(newPollInput, TerminalClock.Milliseconds);
            return false;
        }

        [HarmonyPrefix]
        [HarmonyPatch(typeof(Terminal), "ResetPollInput")]
        /// <summary>A release would empty the program's input, which carries the newest snapshot.</summary>
        private static void ResetPollInput(Terminal __instance, ref bool notifyServer)
        {
            TerminalSession session = TerminalExtensionHost.FindSession(__instance.GetPID());
            if (!notifyServer || session == null || !session.HasInputCapture())
            {
                return;
            }
            session.Keyboard.ReadInputKey("", TerminalClock.Milliseconds);
            notifyServer = false;
        }

        [HarmonyPrefix]
        [HarmonyPatch(typeof(Terminal), "CancelCommand")]
        /// <summary>The game sends <c>CancelScriptServerRpc</c> unless the cancel stops a download, decipher or capture.</summary>
        private static void CancelCommand(
            Terminal __instance,
            bool onlyClient,
            IEnumerator ___downloadProgress,
            Coroutine ___decipherRoutine,
            Coroutine ___aireplayRoutine
        )
        {
            if (
                onlyClient
                || ___downloadProgress != null
                || ___decipherRoutine != null
                || ___aireplayRoutine != null
            )
            {
                return;
            }
            TerminalExtensionHost.FindSession(__instance.GetPID())?.CancelScript();
        }

        [HarmonyPostfix]
        [HarmonyPatch(typeof(SelectableTerminal), "OnDeselect")]
        /// <summary>A terminal without focus gets no key-ups, so its keys are up.</summary>
        private static void Deselect(SelectableTerminal __instance)
        {
            if (__instance.terminal != null)
            {
                TerminalExtensionHost
                    .FindSession(__instance.terminal.GetPID())
                    ?.Keyboard.ReleaseKeys();
            }
        }

        [HarmonyPrefix]
        [HarmonyPatch(typeof(PlayerClientMethods), "CloseProgramClientRpc")]
        private static void CloseProgram(int PID, bool isScript)
        {
            if (!isScript || ContextRegistry.GetContextByPid(PID) == null)
            {
                TerminalExtensionHost.Remove(PID);
            }
        }

        [HarmonyPrefix]
        [HarmonyPatch(typeof(PlayerClientMethods), "CloseConnectionClientRpc")]
        private static void CloseConnection(int terminalPID)
        {
            TerminalExtensionHost.Remove(terminalPID);
        }

        [HarmonyPrefix]
        [HarmonyPatch(typeof(PlayerClientMethods), "CloseWindowsClientRpc")]
        private static void CloseWindows(List<int> PIDs)
        {
            foreach (int pid in PIDs)
            {
                TerminalExtensionHost.Remove(pid);
            }
        }

        [HarmonyPrefix]
        [HarmonyPatch(typeof(Terminal), "CloseTaskBar")]
        private static void CloseTerminal(Terminal __instance)
        {
            TerminalExtensionHost.Remove(__instance.GetPID());
        }
    }
}
