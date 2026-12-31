namespace GreyHackTestSupport.Setup;

internal sealed record GameLayout(string Folder, string Executable)
{
    public string PluginsFolder => Path.Combine(Folder, "BepInEx", "plugins");

    public string ConfigFolder => Path.Combine(Folder, "BepInEx", "config");
}
