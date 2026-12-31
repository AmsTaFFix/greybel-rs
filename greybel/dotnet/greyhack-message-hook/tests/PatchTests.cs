using GreyHackMessageHook.Tests.Support;
using HarmonyLib;
using static GreyHackMessageHook.Tests.Support.PatchSetup;

namespace GreyHackMessageHook.Tests;

public class PatchTests
{
    [Theory]
    [MemberData(nameof(GetPatchClassNames), MemberType = typeof(PatchSetup))]
    public void ShouldPatchTheGamesMethods(string patchClass)
    {
        var harmony = new Harmony("tests." + patchClass);

        try
        {
            var methods = harmony.CreateClassProcessor(PluginAssembly.FindType(patchClass)).Patch();

            Assert.NotEmpty(methods);
        }
        finally
        {
            harmony.UnpatchSelf();
        }
    }

    [Fact]
    public void ShouldPatchWaitGuiEventForTheInputWaitPhase()
    {
        var harmony = new Harmony("tests.wait-gui-event");

        try
        {
            harmony.CreateClassProcessor(typeof(Greybel.GreyInterpreterWaitGuiEventPatch)).Patch();
            var patches = Harmony.GetPatchInfo(RelevantGameMemberTable.InterpreterWaitGuiEvent);

            Assert.Single(patches.Prefixes, patch => patch.owner == harmony.Id);
            Assert.Single(patches.Postfixes, patch => patch.owner == harmony.Id);
        }
        finally
        {
            harmony.UnpatchSelf();
        }
    }
}
