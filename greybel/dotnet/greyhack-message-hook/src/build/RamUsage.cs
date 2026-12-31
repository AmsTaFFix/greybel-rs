using System.Collections.Generic;
using HarmonyLib;

namespace GreyHackMessageHook
{
    [HarmonyPatch(typeof(RamWidget))]
    public static class RamWidgetUpdateProcesosPatch
    {
        [HarmonyPostfix]
        [HarmonyPatch("UpdateProcesos")]
        static void Postfix_UpdateProcesos(
            RamWidget __instance,
            List<Computer.Proceso> origProcesos
        )
        {
            float ramUsedMb = 0f;
            for (int i = 0; i < origProcesos.Count; i++)
            {
                ramUsedMb += origProcesos[i].ramUsedMb;
            }
            RamUsage.TotalRamUsage = ramUsedMb;
        }
    }

    public static class RamUsage
    {
        public static float TotalRamUsage = 0f;

        public static bool HasEnoughRam(float requiredRam)
        {
            return (
                    PlayerClient.Singleton.player.pc.GetHardware().GetTotalMemoryRam()
                    - TotalRamUsage
                ) >= requiredRam;
        }
    }
}
