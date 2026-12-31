namespace GreyHackTestSupport.Setup;

internal static class TestSupportConfig
{
    /// <summary>
    /// The plugin replaces the game's fixed server port 21200 so multiple game copies can run concurrently.
    /// </summary>
    public static void SetPorts(GameLayout game, int testPort, int serverPort)
    {
        Directory.CreateDirectory(game.ConfigFolder);
        File.WriteAllText(
            Path.Combine(game.ConfigFolder, "GreyHackTestSupport.cfg"),
            "[General]\nTestPort = " + testPort + "\nServerPort = " + serverPort + "\n"
        );
    }
}
