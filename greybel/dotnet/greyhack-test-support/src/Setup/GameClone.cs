using GreyHackTestSupport.Platform;

namespace GreyHackTestSupport.Setup;

internal static class GameClone
{
    private static readonly string[] AssemblyPaths =
    [
        Path.Combine(
            "Grey Hack.app",
            "Contents",
            "Resources",
            "Data",
            "Managed",
            "Assembly-CSharp.dll"
        ),
        Path.Combine("Grey Hack_Data", "Managed", "Assembly-CSharp.dll"),
    ];

    public static void Ensure(string source, string clone)
    {
        if (Directory.Exists(clone))
        {
            if (HasSameAssembly(source, clone))
            {
                return;
            }
            Directory.Delete(clone, recursive: true);
        }
        if (OperatingSystem.IsWindows())
        {
            CopyFiles(source, clone);
            return;
        }
        string[] options = OperatingSystem.IsMacOS() ? ["-cR"] : ["-a", "--reflink=auto"];
        ExternalProcess copy = ExternalProcess.Run("cp", [.. options, source, clone]);
        if (!copy.IsSuccess)
        {
            throw new TestSupportException($"cloning {source} into {clone} failed: {copy.Error}");
        }
    }

    private static void CopyFiles(string source, string clone)
    {
        Directory.CreateDirectory(clone);
        foreach (
            string directory in Directory.EnumerateDirectories(
                source,
                "*",
                SearchOption.AllDirectories
            )
        )
        {
            Directory.CreateDirectory(Path.Combine(clone, Path.GetRelativePath(source, directory)));
        }
        foreach (string file in Directory.EnumerateFiles(source, "*", SearchOption.AllDirectories))
        {
            string destination = Path.Combine(clone, Path.GetRelativePath(source, file));
            Directory.CreateDirectory(Path.GetDirectoryName(destination)!);
            File.Copy(file, destination, overwrite: true);
        }
    }

    public static bool HasSameAssembly(string source, string clone)
    {
        foreach (string path in AssemblyPaths)
        {
            string original = Path.Combine(source, path);
            if (File.Exists(original))
            {
                string copy = Path.Combine(clone, path);
                return File.Exists(copy)
                    && File.ReadAllBytes(original).AsSpan().SequenceEqual(File.ReadAllBytes(copy));
            }
        }
        return true;
    }
}
