using GreyHackUtil.Contracts;
using GreyHackUtil.Protocol;
using static GreyHackUtil.Tests.Support.ProtocolSetup;

namespace GreyHackUtil.Tests;

public class ProtocolTests
{
    [Fact]
    public void ShouldKeepTheOrderOfTheVersionBeforeAndAddNewMessagesAfter()
    {
        Direction direction = CreateDirection("NewRpc", "SecondRpc", "FirstRpc");

        var orderedMessages = ProtocolWriter.Order(direction, ["FirstRpc", "SecondRpc"]);

        Assert.Equal(
            ["FirstRpc", "SecondRpc", "NewRpc"],
            orderedMessages.Select(message => message.Name)
        );
    }

    [Fact]
    public void ShouldRefuseAMinorWithoutAMessageOfTheVersionBefore()
    {
        Direction direction = CreateDirection("FirstRpc");

        var orderMessages = () => ProtocolWriter.Order(direction, ["FirstRpc", "MissingRpc"]);

        var error = Assert.Throws<ContractException>(orderMessages);
        Assert.Contains("MissingRpc", error.Message);
    }

    [Fact]
    public void ShouldWrapDocsWithinTheWidth()
    {
        var writer = new CodeWriter();

        using (writer.OpenBlock("message Rpc {", "}"))
        {
            writer.WriteDoc("one two three four\nfive", 18);
        }

        Assert.Equal(
            "message Rpc {\n    /// one two\n    /// three four\n    /// five\n}\n",
            writer.ToString()
        );
    }

    [Theory]
    [InlineData("ssh", "Ssh")]
    [InlineData("bank_account", "BankAccount")]
    [InlineData("Administrative_Action", "AdministrativeAction")]
    [InlineData("EVERYONE", "Everyone")]
    [InlineData("LoginIssues", "LoginIssues")]
    public void ShouldNameMembersInPascalCase(string member, string expectedName)
    {
        string name = ProtocolNameTable.ToMemberName(member);

        Assert.Equal(expectedName, name);
    }

    [Theory]
    [InlineData("context_id", "Message", "ContextId")]
    [InlineData("write", "Message", "Write")]
    [InlineData("message_type", "Message", "MessageTypeField")]
    [InlineData("log", "Log", "LogField")]
    public void ShouldNameTheCSharpPropertiesAsDuplexCsDoes(
        string field,
        string owner,
        string expectedProperty
    )
    {
        string property = ProtocolNameTable.ToPropertyName(field, owner);

        Assert.Equal(expectedProperty, property);
    }
}
