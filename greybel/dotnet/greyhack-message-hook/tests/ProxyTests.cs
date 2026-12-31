using GreyHackMessageHook.Protocol.Provider;
using Typeport.Duplex;

namespace GreyHackMessageHook.Tests;

[Collection(ProxyCollection.Name)]
public class ProxyTests
{
    private const int TimeoutMs = 1000;

    [Fact]
    public async Task ShouldReceiveAReplyThatArrivesBeforeTheRequestReturns()
    {
        var reply = new CloseConnectionClientRpc(-41, "reply", false);

        Message? result = await Proxy.Request(
            () => Proxy.Deliver(reply),
            message => ReferenceEquals(message, reply),
            TimeoutMs
        );

        Assert.Same(reply, result);
    }

    /// <summary>A game context print can cause recursive delivery.</summary>
    [Fact]
    public async Task ShouldReceiveAMessageDeliveredDuringAnotherDelivery()
    {
        var first = new CloseConnectionClientRpc(-42, "first", false);
        var second = new CloseConnectionClientRpc(-42, "second", false);
        Task<Message> secondWait = Proxy.WaitForMessage(
            message => ReferenceEquals(message, second),
            TimeoutMs
        );
        Task<Message> firstWait = Proxy.WaitForMessage(
            message =>
            {
                if (!ReferenceEquals(message, first))
                {
                    return false;
                }
                Proxy.Deliver(second);
                return true;
            },
            TimeoutMs
        );

        Proxy.Deliver(first);

        Assert.Same(first, await firstWait);
        Assert.Same(second, await secondWait);
    }

    [Fact]
    public async Task ShouldEndAWaitAtItsTimeout()
    {
        Message? result = await Proxy.Request(() => { }, _ => false, 10);

        Assert.Null(result);
    }
}

[CollectionDefinition(Name, DisableParallelization = true)]
public class ProxyCollection
{
    public const string Name = "Proxy";
}
