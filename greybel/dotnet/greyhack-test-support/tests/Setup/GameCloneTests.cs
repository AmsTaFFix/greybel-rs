using GreyHackTestSupport.Setup;
using GreyHackTestSupport.Tests.Support;

namespace GreyHackTestSupport.Tests.Setup;

public class GameCloneTests
{
    private static readonly string AssemblyPath = Path.Combine(
        "Grey Hack_Data",
        "Managed",
        "Assembly-CSharp.dll"
    );

    [Fact]
    public void ShouldCreateTheCloneAgainAfterAGameUpdate()
    {
        using var folder = new TemporaryFolder();
        string source = folder.GetPath("game");
        string clone = folder.GetPath("clone");
        WriteGame(source, "0.9.1");
        GameClone.Ensure(source, clone);
        File.WriteAllText(Path.Combine(clone, "world.db"), "saved");

        WriteGame(source, "0.9.2");
        GameClone.Ensure(source, clone);

        Assert.Equal("0.9.2", File.ReadAllText(Path.Combine(clone, AssemblyPath)));
        Assert.False(File.Exists(Path.Combine(clone, "world.db")));
    }

    [Fact]
    public void ShouldReuseCloneWhenAssemblyMatches()
    {
        using var folder = new TemporaryFolder();
        string source = folder.GetPath("game");
        string clone = folder.GetPath("clone");
        WriteGame(source, "0.9.1");
        GameClone.Ensure(source, clone);
        File.WriteAllText(Path.Combine(clone, "world.db"), "saved");

        GameClone.Ensure(source, clone);

        Assert.Equal("saved", File.ReadAllText(Path.Combine(clone, "world.db")));
    }

    private static void WriteGame(string folder, string version)
    {
        string assembly = Path.Combine(folder, AssemblyPath);
        Directory.CreateDirectory(Path.GetDirectoryName(assembly)!);
        File.WriteAllText(assembly, version);
    }
}
