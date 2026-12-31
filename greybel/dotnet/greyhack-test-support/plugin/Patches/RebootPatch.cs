using System;
using HarmonyLib;

namespace GreyHackTestSupport.Plugin.Patches;

/// <summary>
/// Another restart before the boot animation ends would run a second animation at the same time.
/// </summary>
public static class RebootPatch
{
    public static event Action NotifyDesktopReady;

    public static event Action NotifySafeModeReady;

    [HarmonyPatch(typeof(PlayerHelperServer), nameof(PlayerHelperServer.AutorunServerRpc))]
    private static class AutorunServerRpcPatch
    {
        [HarmonyPostfix]
        private static void Postfix()
        {
            NotifyDesktopReady?.Invoke();
        }
    }

    [HarmonyPatch(typeof(Ventana), nameof(Ventana.SetPID))]
    private static class SetPidPatch
    {
        [HarmonyPostfix]
        private static void Postfix(Ventana __instance)
        {
            if (__instance is Terminal)
            {
                NotifySafeModeReady?.Invoke();
            }
        }
    }
}
