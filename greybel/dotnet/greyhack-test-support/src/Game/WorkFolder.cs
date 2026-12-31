using GreyHackTestSupport.Platform;
using GreyHackTestSupport.Session;
using GreyHackTestSupport.Setup;

namespace GreyHackTestSupport.Game;

internal sealed class WorkFolder(string folder)
{
    public string Folder { get; } = folder;

    public string Clone => GetPath("game");

    public string Downloads => GetPath("downloads");

    public string PluginBuilds => GetPath("plugins");

    public string PlayerLog => GetPath("player.log");

    public string SessionFile => GetPath("headless.json");

    public string StopFile => GetPath("headless.stop");

    public string ExitFile => GetPath("headless-exit.json");

    public static WorkFolder CreateFromOption(DirectoryInfo? folder, BepInExMajor major) =>
        new(folder?.FullName ?? Path.Combine(Repository.Target, $"greyhack-game-{(int)major}"));

    public WorkFolderLock LockGame() => WorkFolderLock.Acquire(Folder);

    public WorkFolderLock LockSession() => WorkFolderLock.Acquire(GetPath("session"));

    private string GetPath(string name) => Path.Combine(Folder, name);
}
