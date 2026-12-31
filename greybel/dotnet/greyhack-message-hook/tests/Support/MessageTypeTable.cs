using GreyHackMessageHook.Protocol.Provider;
using Typeport.Duplex;

namespace GreyHackMessageHook.Tests.Support;

internal static class MessageTypeTable
{
    public static IEnumerable<MessageType> All =>
        GreyHack.Definition.Messages.SelectMany(messages => messages);

    public static MessageType GetMessageType(string name) => All.Single(type => type.Name == name);

    public static IEnumerable<object?> GetValues(MessageType type, Typeport.Duplex.Message message)
    {
        MessageOperations operations = GreyHack.Binding.GetMessage(type);
        return Enumerable
            .Range(0, type.Fields.Count)
            .Select(index => operations.GetField(message, index));
    }
}
