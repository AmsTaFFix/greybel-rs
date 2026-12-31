using System;
using HarmonyLib;
using UI.Dialogs;

namespace GreyHackMessageHook
{
    /// <summary>
    /// Colors Greybel's windows with a theme the player applies: the Appearance settings' Apply and the desktop's
    /// start both end with the taskbar's <c>ApplyTheme</c>.
    /// </summary>
    [HarmonyPatch(typeof(uDialog_TaskBar))]
    public static class ThemePatch
    {
        [HarmonyPostfix]
        [HarmonyPatch(nameof(uDialog_TaskBar.ApplyTheme))]
        static void ApplyThemePostfix(UI_Theme tema)
        {
            try
            {
                ThemeBinding.ApplyAll(tema);
            }
            catch (Exception error)
            {
                Logger.LogError("Greybel's windows failed to take the theme: " + error);
            }
        }
    }
}
