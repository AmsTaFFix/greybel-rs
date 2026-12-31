using System.Security.Cryptography;
using System.Text;
using GreyHackTestSupport.Game;
using GreyHackTestSupport.Platform;

namespace GreyHackTestSupport.Setup;

internal static class PluginBuildTable
{
    public static readonly PluginBuild TestSupport = new(
        "GreyHackTestSupport",
        "GreyHackTestSupport",
        "GreyHackTestSupport"
    );

    public static readonly (PluginBuild Plugin, string Project)[] Plugins =
    [
        (PluginBuild.MessageHook, "greyhack-message-hook/src"),
        (TestSupport, "greyhack-test-support/plugin"),
    ];

    private static readonly string BuildLockFolder = Path.Combine(
        Repository.Target,
        "tmp",
        "greyhack-plugin-build"
    );

    private static readonly string[] SourceExtensions = [".cs", ".csproj", ".props", ".targets"];

    /// <summary>Restart a game session when its .NET plugin sources change.</summary>
    public static string ComputeSourceHash()
    {
        var files = Directory
            .EnumerateFiles(Repository.Dotnet, "*", SearchOption.AllDirectories)
            .Select(file => Path.GetRelativePath(Repository.Dotnet, file).Replace('\\', '/'))
            .Where(path =>
                SourceExtensions.Contains(Path.GetExtension(path))
                && !path.Split('/').Any(part => part is "bin" or "obj")
            )
            .Order(StringComparer.Ordinal);
        using var hash = IncrementalHash.CreateHash(HashAlgorithmName.SHA256);
        foreach (string path in files)
        {
            hash.AppendData(Encoding.UTF8.GetBytes(path + "\n"));
            hash.AppendData(File.ReadAllBytes(Path.Combine(Repository.Dotnet, path)));
        }
        return Convert.ToHexString(hash.GetHashAndReset());
    }

    public static void Install(WorkFolder folder, GameLayout game, BepInExMajor major)
    {
        if (Directory.Exists(game.PluginsFolder))
        {
            Directory.Delete(game.PluginsFolder, recursive: true);
        }
        foreach (var (plugin, project) in Plugins)
        {
            string assembly = plugin.GetAssemblyName(major);
            string output = Path.Combine(folder.PluginBuilds, assembly);
            Build(Path.Combine(Repository.Dotnet, project), $"Debug-BepInEx{(int)major}", output);
            Install(game, plugin, major, Path.Combine(output, assembly + ".dll"));
        }
    }

    private static void Install(
        GameLayout game,
        PluginBuild plugin,
        BepInExMajor major,
        string assembly
    )
    {
        if (plugin == PluginBuild.MessageHook)
        {
            SetupTool.InstallHook(game, major, assembly);
            return;
        }
        Directory.CreateDirectory(game.PluginsFolder);
        foreach (string file in new[] { assembly, Path.ChangeExtension(assembly, ".pdb") })
        {
            if (File.Exists(file))
            {
                File.Copy(
                    file,
                    Path.Combine(game.PluginsFolder, Path.GetFileName(file)),
                    overwrite: true
                );
            }
        }
    }

    /// <summary>
    /// The game copies build the same projects, which share their intermediate folders, so one copy builds at a time.
    /// </summary>
    private static void Build(string project, string configuration, string output)
    {
        using WorkFolderLock buildLock = WorkFolderLock.Acquire(BuildLockFolder);
        ExternalProcess build = ExternalProcess.Run(
            "dotnet",
            "build",
            "--nologo",
            "-v",
            "q",
            "--configuration",
            configuration,
            "-o",
            output,
            project
        );
        if (!build.IsSuccess)
        {
            throw new TestSupportException(
                $"dotnet build of {project} failed:\n{build.Output}{build.Error}"
            );
        }
    }
}
