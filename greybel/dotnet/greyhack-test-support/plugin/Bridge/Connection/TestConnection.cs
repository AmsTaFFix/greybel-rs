using GreyHackTestSupport.Protocol.Provider;
using Typeport.Duplex;

namespace GreyHackTestSupport.Plugin.Bridge.Connection;

internal sealed class TestConnection(Hub hub)
{
    private TestSupportPluginChannel channel;
    private bool isCloseComplete;

    public void Attach(TestSupportPluginChannel connectionChannel)
    {
        channel = connectionChannel;
        channel.OnClose += _ => isCloseComplete = true;
    }

    public void AddCloseListener(System.Action listener)
    {
        channel.OnClose += _ => listener();
    }

    public void Send(ReplyRpc reply)
    {
        hub.Post(() =>
        {
            if (!isCloseComplete)
            {
                channel.Send(reply);
            }
        });
    }
}
