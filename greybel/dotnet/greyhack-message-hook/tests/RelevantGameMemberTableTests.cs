using System.Reflection;

namespace GreyHackMessageHook.Tests;

public class RelevantGameMemberTableTests
{
    [Fact]
    public void ShouldFindEveryMemberThePluginReachesByReflection()
    {
        IReadOnlyList<string> absent = RelevantGameMemberTable.GetMissingMembers();

        Assert.Empty(absent);
    }

    [Fact]
    public void ShouldFindTheScriptWindowMembersOfGreyHack7442()
    {
        IReadOnlyList<string> absent = RelevantGameMemberTable.GetMissingOptionalMembers();

        Assert.Empty(absent);
        Assert.Equal(
            "ScriptGui.GuiState",
            RelevantGameMemberTable.InterpreterGui.FieldType.FullName
        );
    }

    [Fact]
    public void ShouldReportAMissingOptionalMemberApartFromTheMandatoryOnes()
    {
        Assert.Equal(
            new[] { nameof(GameTableOfAnOlderGame.Mandatory) },
            RelevantGameMemberTable.GetMissingMembers(
                typeof(GameTableOfAnOlderGame),
                isOptional: false
            )
        );
        Assert.Equal(
            new[] { nameof(GameTableOfAnOlderGame.Gui) },
            RelevantGameMemberTable.GetMissingMembers(
                typeof(GameTableOfAnOlderGame),
                isOptional: true
            )
        );
    }

    private static class GameTableOfAnOlderGame
    {
        public static readonly FieldInfo? Mandatory = null;

        [OptionalMember]
        public static readonly FieldInfo? Gui = null;

        public static readonly FieldInfo Present = typeof(string).GetField(nameof(string.Empty))!;
    }
}
