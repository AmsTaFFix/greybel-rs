using System.IO;
using BepInEx;
using BepInEx.Configuration;
using BepInEx.Logging;
using GreyHackBrowser.Native;
using HarmonyLib;
#if BEPINEX6
using BepInEx.Unity.Mono;
#endif

namespace GreyHackBrowser
{
    [BepInPlugin(PluginInfo.PLUGIN_GUID, PluginInfo.PLUGIN_NAME, PluginInfo.PLUGIN_VERSION)]
    public class Plugin : BaseUnityPlugin
    {
        public static Harmony Harmony = new Harmony("mod.greyhack_browser");
        public static ConfigEntry<bool> Active;
        public static ManualLogSource Log;

        public static string Folder => Path.GetDirectoryName(typeof(Plugin).Assembly.Location);

        void Awake()
        {
            Log = Logger;
            Active = Config.Bind(
                "General",
                "Enabled",
                true,
                "Render the in-game browser's pages with Ultralight instead of the game's PowerUI"
            );

            Harmony.PatchAll();
        }

        void OnApplicationQuit()
        {
            BrowserBridge.Stop();
        }
    }
}
