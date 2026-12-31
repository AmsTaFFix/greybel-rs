using GreyHackTestSupport.Game;

namespace GreyHackTestSupport.Setup;

internal static class BepInExSetup
{
    public static void Ensure(WorkFolder folder, GameLayout game, BepInExMajor major) =>
        SetupTool.EnsureBepInEx(game, major, folder.Downloads);
}
