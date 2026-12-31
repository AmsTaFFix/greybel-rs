using System.Collections.Generic;
using HarmonyLib;
using UI.Dialogs;

namespace GreyHackMessageHook
{
    /// <summary>
    /// Windows the player never sees: the deploy script's code editor and terminal. Their processes and server-side
    /// behaviour stay as they are. A new window is invisible until <c>ProgramWindow.DelayShowWindow</c> shows it and
    /// adds it to the taskbar a frame after it opens; a hidden window skips both, so it has no taskbar button and
    /// never takes the focus.
    /// </summary>
    public static class HiddenWindowTable
    {
        private static readonly HashSet<uDialog> Dialogs = new HashSet<uDialog>();

        /// <summary>On Unity's main thread, in the frame the window opens.</summary>
        public static void Hide(Ventana window)
        {
            Dialogs.RemoveWhere(dialog => dialog == null);
            uDialog dialog = window.GetComponentInParent<uDialog>();
            if (dialog != null)
            {
                Dialogs.Add(dialog);
            }
        }

        public static bool Contains(uDialog dialog)
        {
            return dialog != null && Dialogs.Contains(dialog);
        }
    }

    [HarmonyPatch(typeof(uDialog))]
    public static class HiddenDialogPatch
    {
        [HarmonyPrefix]
        [HarmonyPatch(nameof(uDialog.Show))]
        static bool ShowPrefix(uDialog __instance)
        {
            return !HiddenWindowTable.Contains(__instance);
        }

        [HarmonyPrefix]
        [HarmonyPatch(nameof(uDialog.Focus))]
        static bool FocusPrefix(uDialog __instance)
        {
            return !HiddenWindowTable.Contains(__instance);
        }
    }

    [HarmonyPatch(typeof(uDialog_TaskBar))]
    public static class HiddenTaskPatch
    {
        [HarmonyPrefix]
        [HarmonyPatch(nameof(uDialog_TaskBar.AddTask))]
        static bool AddTaskPrefix(uDialog dialog)
        {
            return !HiddenWindowTable.Contains(dialog);
        }
    }
}
