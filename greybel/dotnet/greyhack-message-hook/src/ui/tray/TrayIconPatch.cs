using System;
using HarmonyLib;

namespace GreyHackMessageHook
{
    /// <summary>
    /// Adds Greybel's tray icon when a desktop starts its chat icon, which every desktop does, also in single-player,
    /// where the chat icon then hides itself.
    /// </summary>
    [HarmonyPatch(typeof(IconBarChat))]
    public static class TrayIconPatch
    {
        [HarmonyPostfix]
        [HarmonyPatch("Start")]
        static void StartPostfix(IconBarChat __instance)
        {
            try
            {
                HookDesktop.ShowTray(__instance);
            }
            catch (Exception error)
            {
                Logger.LogError("The Greybel tray icon failed: " + error);
            }
        }
    }
}
