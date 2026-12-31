namespace GreyHackMessageHook.Tests;

public class DeploySessionTests
{
    [Fact]
    public void ShouldTypeEachArgumentAfterTheProgramPath()
    {
        Assert.Equal(
            "/x1 --temporary-folder=/root/.greybel-x1y2 --record=.greybel-assets-3fa9c2",
            DeploySession.CreateCommandLine(
                "/x1",
                ["--temporary-folder=/root/.greybel-x1y2", "--record=.greybel-assets-3fa9c2"]
            )
        );
        Assert.Equal("/x1", DeploySession.CreateCommandLine("/x1", []));
    }

    [Theory]
    [InlineData("")]
    [InlineData("--record=a b")]
    public void ShouldRefuseAnArgumentThatGreyHackWouldSplit(string argument)
    {
        Assert.Throws<ArgumentException>(() => DeploySession.CreateCommandLine("/x1", [argument]));
    }
}
