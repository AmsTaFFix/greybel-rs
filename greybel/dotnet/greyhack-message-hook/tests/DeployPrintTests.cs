using GreyHackMessageHook.Deploy;

namespace GreyHackMessageHook.Tests;

public class DeployPrintTests
{
    private const string Progress = "\u001b]gb;0,0,1|2,13,4|/root/a.txtabcd\u0007";

    [Fact]
    public void ShouldSeparateProgressLinesFromTheSentencesAfterThem()
    {
        var progressLines = new List<string>();

        string visibleText = DeployPrint.Split(Progress + "\nwritten /root/a.txt", progressLines);

        Assert.Equal([Progress], progressLines);
        Assert.Equal("written /root/a.txt", visibleText);
    }

    [Fact]
    public void ShouldShowNothingOfAPrintOfProgressLinesOnly()
    {
        var progressLines = new List<string>();

        Assert.Null(DeployPrint.Split(Progress + "\n" + Progress, progressLines));
        Assert.Equal(2, progressLines.Count);
    }

    [Fact]
    public void ShouldReadTheProgressValuesOfALine()
    {
        List<Progress> steps = DeployPrint.ReadProgress("\u001b]gb;0,0,1|7,25,2|\u0007");

        var plan = Assert.IsType<Progress.Plan>(Assert.Single(steps));
        Assert.Equal((25u, 2u), (plan.WriteCount, plan.CompileCount));
    }

    [Fact]
    public void ShouldReadAWrittenPathWithAVerticalBar()
    {
        List<Progress> steps = DeployPrint.ReadProgress("\u001b]gb;0,0,1|2,9,4|/root/a|b\u0007");

        var write = Assert.IsType<Progress.Write>(Assert.Single(steps));
        Assert.Equal("/root/a|b", write.Path);
    }

    [Theory]
    [InlineData("written /root/a.txt")]
    [InlineData("\u001b]gb;0,1,1|7,25|\u0007")]
    [InlineData("\u001b]gb;0,0,1|99|\u0007")]
    [InlineData("\u001b]gb;1,0,1|7,25,2|\u0007")]
    public void ShouldReadNothingOfALineThatDoesntDecode(string line)
    {
        Assert.Empty(DeployPrint.ReadProgress(line));
    }
}
