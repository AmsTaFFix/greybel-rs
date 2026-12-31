using System;
using System.Linq;
using GreyHackTestSupport.Plugin.Bridge.Game;
using GreyHackTestSupport.Protocol.Provider;
using UnityEngine;
using Util;
using Object = UnityEngine.Object;

namespace GreyHackTestSupport.Plugin.Bridge.Fixtures;

/// <summary>
/// The game's built-in color schemes, applied as <c>Apariencia.OnApplyChanges</c> applies them but without
/// <c>PlayerPrefs</c> or the server's theme file, so other games and later tests retain their own.
/// </summary>
internal sealed class ThemeFixture : IFixture
{
    private UI_Theme original;

    public void Reset()
    {
        if (original == null)
        {
            return;
        }
        UI_Theme theme = original;
        original = null;
        if (PlayerClient.Singleton?.player?.pc != null)
        {
            Show(theme);
        }
    }

    public Reply Apply(ApplyThemeRpc request)
    {
        Apariencia appearance =
            Resources.FindObjectsOfTypeAll<Apariencia>().FirstOrDefault()
            ?? throw new InvalidOperationException("The game has no Appearance settings");
        TextAsset file =
            appearance.defaultThemes.FirstOrDefault(asset =>
                asset != null && asset.name == request.Name
            )
            ?? throw new InvalidOperationException(
                "The game has no theme \""
                    + request.Name
                    + "\" among "
                    + string.Join(", ", appearance.defaultThemes.Select(asset => asset.name))
            );
        original ??= OS.GetThemeFromFile();
        Show(Serialization.DeserializeFromString<UI_Theme>(file.text));
        return new Reply.Application();
    }

    private static void Show(UI_Theme theme)
    {
        GameField.ComputerTheme.SetValue(PlayerClient.Singleton.player.pc, theme);
        foreach (Ventana window in Object.FindObjectsOfType<Ventana>())
        {
            if (window.GetComponent<PreviewSampleTerminal>() == null)
            {
                window.ApplyTheme(theme);
            }
        }
        Object.FindObjectOfType<DesktopFinder>()?.ApplyTheme(theme);
        NetworksUI.Singleton?.ApplyTheme();
        Notifications.Singleton?.ApplyTheme();
    }
}
