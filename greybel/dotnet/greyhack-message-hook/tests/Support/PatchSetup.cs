using HarmonyLib;

namespace GreyHackMessageHook.Tests.Support;

internal static class PatchSetup
{
    public static TheoryData<string> GetPatchClassNames() =>
        new(PluginAssembly.FindPatchClasses().Select(type => type.FullName!));
}
