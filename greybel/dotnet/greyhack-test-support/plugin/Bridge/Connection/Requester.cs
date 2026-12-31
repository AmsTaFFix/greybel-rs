using GreyHackTestSupport.Protocol.Provider;

namespace GreyHackTestSupport.Plugin.Bridge.Connection;

internal sealed class Requester(TestConnection connection, uint request)
{
    public void Reply(Reply reply)
    {
        connection.Send(new ReplyRpc(request, reply));
    }

    public void Fail(System.Exception error)
    {
        Reply(new Reply.TestFailure(new TestFailureReply(error.ToString())));
    }
}
