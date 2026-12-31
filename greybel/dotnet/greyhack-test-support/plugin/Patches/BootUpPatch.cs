using System.Collections.Generic;
using System.Reflection;
using System.Reflection.Emit;
using System.Runtime.CompilerServices;
using HarmonyLib;

namespace GreyHackTestSupport.Plugin.Patches;

[HarmonyPatch(typeof(BootUp))]
public static class BootUpPatch
{
    public const string Ready = "GreyHackTestSupport - desktop ready";

    [HarmonyPostfix]
    [HarmonyPatch("ResumeBoot")]
    static void Postfix_ResumeBoot()
    {
        UnityEngine.Debug.Log(Ready);
    }

    private static bool ShouldShowTutorial(Tutorial.Steps state, int defaultValue) => false;

    private static bool IsTutorialEnabled() => false;

    /// <summary>Test desktops skip Welcome and tutorials because all game copies share the machine's preferences.</summary>
    [HarmonyPatch]
    private static class AnimLoadDesktopPatch
    {
        private static MethodBase TargetMethod() =>
            AccessTools.Method(
                AccessTools
                    .Method(typeof(BootUp), "AnimLoadDesktop")
                    .GetCustomAttribute<IteratorStateMachineAttribute>()
                    .StateMachineType,
                "MoveNext"
            );

        [HarmonyTranspiler]
        private static IEnumerable<CodeInstruction> Transpiler(
            IEnumerable<CodeInstruction> instructions
        )
        {
            var replacements = new Dictionary<MethodInfo, MethodInfo>
            {
                [AccessTools.Method(typeof(Tutorial), nameof(Tutorial.ShouldShowTutorial))] =
                    AccessTools.Method(typeof(BootUpPatch), nameof(ShouldShowTutorial)),
                [AccessTools.Method(typeof(Tutorial), nameof(Tutorial.IsTutorialEnabled))] =
                    AccessTools.Method(typeof(BootUpPatch), nameof(IsTutorialEnabled)),
            };

            foreach (CodeInstruction instruction in instructions)
            {
                if (
                    instruction.operand is MethodInfo method
                    && replacements.TryGetValue(method, out MethodInfo replacement)
                )
                {
                    yield return new CodeInstruction(OpCodes.Call, replacement).MoveLabelsFrom(
                        instruction
                    );
                }
                else
                {
                    yield return instruction;
                }
            }
        }
    }
}
