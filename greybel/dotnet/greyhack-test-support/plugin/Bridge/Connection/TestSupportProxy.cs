using System;
using System.Collections.Generic;
using System.Net;
using GreyHackTestSupport.Protocol.Provider;
using Typeport.Duplex;
using Typeport.Duplex.Provider.Driver.Stream;

namespace GreyHackTestSupport.Plugin.Bridge.Connection;

internal sealed class TestSupportProxy : IDisposable
{
    private readonly Hub hub = new Hub();
    private readonly List<TestSupportPluginChannel> channels = new List<TestSupportPluginChannel>();
    private TcpServer server;

    private Func<TestConnection, TestSupportPluginRouter> createRouter;

    public IPEndPoint Endpoint =>
        server?.Endpoint ?? throw new InvalidOperationException("The test proxy isn't started");

    public void Start(
        IPEndPoint endpoint,
        Func<TestConnection, TestSupportPluginRouter> createRouter
    )
    {
        if (server != null)
        {
            throw new InvalidOperationException("The test proxy is already started");
        }
        this.createRouter = createRouter;
        server = new TcpServer(hub, endpoint, Accept);
        hub.Start("greyhack test support hub");
        server.Start();
    }

    private void Accept(Transport transport)
    {
        var connection = new TestConnection(hub);
        var channel = new TestSupportPluginChannel(transport, createRouter(connection));
        connection.Attach(channel);
        channels.Add(channel);
        channel.OnClose += _ => channels.Remove(channel);
    }

    public void Dispose()
    {
        if (server == null)
        {
            return;
        }
        server.Dispose();
        hub.Post(() =>
        {
            foreach (TestSupportPluginChannel channel in channels.ToArray())
            {
                channel.Close();
            }
            hub.Stop();
        });
        server = null;
    }
}
