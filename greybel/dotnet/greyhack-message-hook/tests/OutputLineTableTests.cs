using GreyHackMessageHook.TerminalExtension;

namespace GreyHackMessageHook.Tests;

public class OutputLineTableTests
{
    [Fact]
    public void GroupSplitLineModels()
    {
        string longLine = new string('x', 300);
        var table = new OutputLineTable();
        int modelCount = OutputLineTable.SplitModels($"first\n{longLine}\nlast").Count;

        table.Add($"first\n{longLine}\nlast", false, 0, modelCount);
        ModelRange range = table.Replace(1, 1, modelCount);

        Assert.Equal(4, modelCount);
        Assert.Equal(3, table.GetCount());
        Assert.Equal(1, range.Start);
        Assert.Equal(2, range.Count);
    }

    [Fact]
    public void RemoveLinesByModelCount()
    {
        string longLine = new string('x', 300);
        var table = new OutputLineTable();
        table.Add($"first\n{longLine}\nlast", false, 0, 4);

        ModelRange range = table.Remove(2, 4);

        Assert.Equal(1, range.Start);
        Assert.Equal(3, range.Count);
        Assert.Equal(1, table.GetCount());
    }

    [Fact]
    public void MergeContinuedLine()
    {
        var table = new OutputLineTable();
        table.Add("a\nb", false, 0, 2);

        table.Add("c", false, 2, 2);

        Assert.Equal(2, table.GetCount());
    }

    [Fact]
    public void IgnoreReplacementOutsideLines()
    {
        var table = new OutputLineTable();
        table.Add("only", false, 0, 1);

        ModelRange range = table.Replace(1, 1, 1);

        Assert.Equal(0, range.Count);
        Assert.Equal(1, table.GetCount());
    }

    [Fact]
    public void MatchGameLineSplitRules()
    {
        string tags = "<color=red>" + new string('x', 200) + "</color>";

        Assert.Single(OutputLineTable.SplitModels(new string('x', 256)));
        Assert.Equal(2, OutputLineTable.SplitModels(new string('x', 300)).Count);
        Assert.Single(OutputLineTable.SplitModels(tags));
        Assert.Equal(new[] { "a", "b" }, OutputLineTable.SplitModels("a\r\nb"));
    }
}
