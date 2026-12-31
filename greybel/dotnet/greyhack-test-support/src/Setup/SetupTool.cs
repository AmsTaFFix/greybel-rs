using GreyHackTestSupport.Platform;
using Typeport.Typecast.Json.Read;

namespace GreyHackTestSupport.Setup;

/// <summary>
/// greyhack-setup is the command line of <c>apps/rs/greyhack-setup-wizard</c>, built without its window.
/// </summary>
internal static class SetupTool
{
    public static GameLayout Locate() => ReadGame(Run(["status"]));

    public static GameLayout Read(string folder) => ReadGame(Run(["status", "--game", folder]));

    public static void EnsureBepInEx(GameLayout game, BepInExMajor major, string downloads)
    {
        StatusReport report = Run(["status", "--game", game.Folder]);
        BepInExReleaseLink release = report.BepinexReleases.Single(release =>
            release.Major == major
        );
        if (
            report.Status.Bepinex is { } installation
            && installation.Major == major
            && installation.Version == release.Version
        )
        {
            return;
        }
        Run([
            "bepinex",
            "install",
            "--bepinex",
            ((int)major).ToString(),
            "--game",
            game.Folder,
            "--cache",
            downloads,
            "--yes",
        ]);
    }

    public static void InstallHook(GameLayout game, BepInExMajor major, string assembly) =>
        Run([
            "hook",
            "install",
            "--assembly",
            assembly,
            "--bepinex",
            ((int)major).ToString(),
            "--game",
            game.Folder,
        ]);

    public static void SetPort(GameLayout game, int port) =>
        Run(["configure", "--port", port.ToString(), "--game", game.Folder]);

    /// <summary>
    /// <paramref name="features"/> are names as greyhack-setup's <c>--features</c> takes them; an empty list enables
    /// none.
    /// </summary>
    public static void SetFeatures(GameLayout game, IReadOnlyList<string> features) =>
        Run(["configure", "--features", .. features, "--game", game.Folder]);

    private static StatusReport Run(IEnumerable<string> arguments)
    {
        ExternalProcess run = ExternalProcess.Run(
            "cargo",
            [
                "run",
                "--quiet",
                "--manifest-path",
                Repository.AppsManifest,
                "--package",
                "greyhack-setup-wizard",
                "--no-default-features",
                "--",
                .. arguments,
                "--json",
            ]
        );
        StatusReport? last = null;
        foreach (string line in run.Output.Split('\n', StringSplitOptions.RemoveEmptyEntries))
        {
            switch (JsonReader.Parse(line).ReadDocument(SetupEventCodec.Read))
            {
                case SetupEvent.Error error:
                    throw new TestSupportException($"greyhack-setup: {error.Message}");
                case SetupEvent.Status status:
                    last = status.Value;
                    break;
                case SetupEvent.Done completion:
                    last = completion.Value;
                    break;
            }
        }
        return run.IsSuccess && last is { } report
            ? report
            : throw new TestSupportException($"greyhack-setup failed:\n{run.Error}");
    }

    private static GameLayout ReadGame(StatusReport report) =>
        new(report.Status.Folder, report.Status.Executable);
}
