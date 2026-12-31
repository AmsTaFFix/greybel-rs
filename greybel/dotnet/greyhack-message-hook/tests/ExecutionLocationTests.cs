using GreyHackMessageHook.Greybel;
using Miniscript;

namespace GreyHackMessageHook.Tests;

public class ExecutionLocationTests
{
    [Theory]
    [InlineData(
        "peek = function(value)\n  return value.missing\nend function\nx = peek(null)\nprint \"z\"",
        "2 4"
    )]
    [InlineData("x = null\nx.y = 1\nprint \"z\"", "2")]
    [InlineData(
        "peek = function(value)\n  value.y = 1\nend function\npeek(null)\nprint \"z\"",
        "2 4"
    )]
    [InlineData(
        "peek = function(value)\n  return value.missing\nend function\nwrap = function(value)\n  return peek(value)\nend function\nprint wrap(null)",
        "2 5 7"
    )]
    [InlineData(
        "first = function(value)\n  return value.missing\nend function\nfirst(null)",
        "2 4"
    )]
    public void ShouldNameTheLineEachFrameRunsWhenTheProgramFails(string source, string lines)
    {
        var parser = new Miniscript.Parser { errorContext = "/main.src" };
        parser.Parse(source);
        TAC.Machine machine = parser.CreateVM(null);
        List<SourceLoc?>? stack = null;

        try
        {
            while (!machine.done)
            {
                machine.Step();
            }
        }
        catch (MiniscriptException)
        {
            stack = TacContextAccessor
                .GetStack(machine)
                .Select(TacContextAccessor.GetExecutionLocation)
                .ToList();
        }

        Assert.NotNull(stack);
        Assert.Equal(lines, string.Join(" ", stack.Select(location => location?.lineNum)));
    }

    [Theory]
    [InlineData(0, 1)]
    [InlineData(2, 2)]
    [InlineData(3, 3)]
    public void ShouldTakeTheFirstLineBeforeAFrameRunsAndTheLastAfterItsEnd(int lineNum, int line)
    {
        var code = new List<TAC.Line>();
        for (int index = 1; index <= 3; index++)
        {
            code.Add(
                new TAC.Line(null, TAC.Line.Op.AssignImplicit)
                {
                    location = new SourceLoc("/main.src", index),
                }
            );
        }
        var context = new TAC.Context(code) { lineNum = lineNum };

        Assert.Equal(line, TacContextAccessor.GetExecutionLocation(context)?.lineNum);
        Assert.Null(TacContextAccessor.GetExecutionLocation(new TAC.Context(new List<TAC.Line>())));
    }
}
