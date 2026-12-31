using System;
using HarmonyLib;
using NetworkMessages;

namespace GreyHackTestSupport.Plugin.Patches;

/// <summary>
/// Readiness waits for the desktop, which reconnects saved Wi-Fi before startup scripts run
/// (<c>BootUp.AnimLoadDesktop</c>); a new computer has none, so an earlier test network would be disconnected.
/// </summary>
public static class NewPlayerPatch
{
    public static event Action NotifyNewComputer;

    private static volatile bool isDesktopLoadActive;

    [HarmonyPatch(typeof(InstallOS), nameof(InstallOS.ShowUserConfig))]
    private static class ShowUserConfigPatch
    {
        [HarmonyPrefix]
        private static bool Prefix()
        {
            UnityEngine.Debug.Log("GreyHackTestSupport - installing the new player's computer");
            MessageServer install = new MessageServer(
                IdServer.CrearPlayerPcServerRpc,
                PlayerFixture.TestUser,
                PlayerFixture.MachineName,
                PlayerFixture.TestUser,
                false,
                true
            );
            PlayerClient.Singleton.SendData(install);

            return false;
        }
    }

    [HarmonyPatch(typeof(PlayerClientMethods), "CrearPlayerPcClientRpc")]
    private static class CrearPlayerPcClientRpcPatch
    {
        [HarmonyPostfix]
        private static void Postfix()
        {
            UnityEngine.Debug.Log("GreyHackTestSupport - the new player's computer is installed");
            isDesktopLoadActive = true;
        }
    }

    [HarmonyPatch(typeof(PlayerHelperServer), nameof(PlayerHelperServer.AutorunServerRpc))]
    private static class AutorunServerRpcPatch
    {
        [HarmonyPostfix]
        private static void Postfix()
        {
            if (!isDesktopLoadActive)
            {
                return;
            }

            isDesktopLoadActive = false;
            UnityEngine.Debug.Log("GreyHackTestSupport - the new player's desktop is loaded");
            NotifyNewComputer?.Invoke();
        }
    }
}
