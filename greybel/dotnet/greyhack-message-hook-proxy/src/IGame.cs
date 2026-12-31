#nullable enable
using Typeport.Duplex;

namespace GreyHackMessageHook;

public interface IGame
{
    void Send(Message message);
}
