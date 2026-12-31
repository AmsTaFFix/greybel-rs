#nullable enable
namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>A command that can't be parsed or executed; the message matches the Rust crate's.</summary>
    public sealed class TerminalCommandException : System.Exception
    {
        public TerminalCommandException(string message, string? command = null)
            : base(message)
        {
            Command = command;
        }

        public string? Command { get; }
    }
}
