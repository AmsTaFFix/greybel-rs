using GreyHackBrowser.GameBrowser;
using HarmonyLib;

namespace GreyHackBrowser.GameTests;

public class PatchTests
{
    [Fact]
    public void ShouldPatchTheBrowsersMethods()
    {
        var harmony = new Harmony("tests.HtmlBrowserPatch");

        try
        {
            harmony.CreateClassProcessor(typeof(HtmlBrowserPatch)).Patch();

            Assert.Equal(
                ["AddListeners", "CloseTaskBar", "LoadWebpage", "ShowPanel", "Update"],
                harmony.GetPatchedMethods().Select(method => method.Name).Order()
            );
        }
        finally
        {
            harmony.UnpatchSelf();
        }
    }
}
