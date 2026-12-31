using System.Collections;
using System.Collections.Generic;
using System.Reflection;
using System.Reflection.Emit;
using HarmonyLib;
using UnityEngine;

namespace GreyHackTestSupport.Plugin.Patches;

[HarmonyPatch(typeof(BiosMenu))]
public static class BiosMenuPatch
{
    private const string DeletePlayerPreference = "user_force_gameover";

    /// <summary>
    /// The first start deletes the computer so a broken one left by an earlier run cannot block startup.
    /// </summary>
    public static bool DeleteComputer { get; set; } = true;

    [HarmonyPostfix]
    [HarmonyPatch("Start")]
    static void Postfix_Start(BiosMenu __instance)
    {
        __instance.StartCoroutine(StartSinglePlayer(__instance));
    }

    static IEnumerator StartSinglePlayer(BiosMenu menu)
    {
        yield return null;
        UnityEngine.Debug.Log("GreyHackTestSupport - starting single player");
        menu.OnSelectSinglePlayer();
        menu.OnStartGame();
    }

    /// <summary>
    /// All game copies share one player-preference file and each menu clears this option on open, so another copy
    /// could clear it between assignment and login.
    /// </summary>
    private static int ConsumeDeletePlayerPreference(string key, int defaultValue)
    {
        if (key != DeletePlayerPreference)
        {
            return PlayerPrefs.GetInt(key, defaultValue);
        }

        bool delete = DeleteComputer;

        DeleteComputer = false;

        return delete ? 1 : 0;
    }

    [HarmonyPatch(typeof(PlayerClientMethods), nameof(PlayerClientMethods.StartClient))]
    private static class StartClientPatch
    {
        [HarmonyTranspiler]
        private static IEnumerable<CodeInstruction> Transpiler(
            IEnumerable<CodeInstruction> instructions
        )
        {
            MethodInfo getIntMethod = AccessTools.Method(
                typeof(PlayerPrefs),
                nameof(PlayerPrefs.GetInt),
                new[] { typeof(string), typeof(int) }
            );
            MethodInfo consumeMethod = AccessTools.Method(
                typeof(BiosMenuPatch),
                nameof(ConsumeDeletePlayerPreference)
            );

            foreach (CodeInstruction instruction in instructions)
            {
                yield return instruction.Calls(getIntMethod)
                    ? new CodeInstruction(OpCodes.Call, consumeMethod).MoveLabelsFrom(instruction)
                    : instruction;
            }
        }
    }
}
