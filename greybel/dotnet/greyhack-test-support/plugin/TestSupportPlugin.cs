using BepInEx;
using GreyHackTestSupport.Plugin.Bridge;
using GreyHackTestSupport.Plugin.Bridge.Game;
using GreyHackTestSupport.Plugin.Patches;
using HarmonyLib;
#if BEPINEX6
using BepInEx.Unity.Mono;
#endif

namespace GreyHackTestSupport.Plugin;

[BepInPlugin(PluginInfo.PLUGIN_GUID, PluginInfo.PLUGIN_NAME, PluginInfo.PLUGIN_VERSION)]
public class TestSupportPlugin : BaseUnityPlugin
{
    private readonly Harmony harmony = new Harmony("mod.greyhack_test_support");
    private TestSupportBridge bridge;

    void Awake()
    {
        if (GameMemberTable.GetMissingMembers() is { Count: > 0 } absent)
        {
            Logger.LogError(
                $"The game has none of these members the test support reads: {string.Join(", ", absent)}"
            );
        }
        MusicPlayerPatch.Mute();
        ServerPortPatch.Port = Config
            .Bind("General", "ServerPort", 21200, "Port of the game's single-player server")
            .Value;
        harmony.PatchAll();
        bridge = new TestSupportBridge(
            Config
                .Bind("General", "TestPort", 0, "Port of the test-only setup/query protocol")
                .Value
        );
    }

    void Update()
    {
        bridge?.FrameDelay.Wait();
    }

    void OnDestroy()
    {
        bridge?.Dispose();
    }
}
