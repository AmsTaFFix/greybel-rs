#nullable enable
using System;
using System.Collections.Generic;
using System.Net;
using GreyHackMessageHook.Protocol.Provider;
using Typeport.Duplex;
using Typeport.Duplex.Provider.Driver.Stream;

namespace GreyHackMessageHook;

public sealed class MessageProxy : IDisposable
{
    private readonly IGame game;
    private readonly IProxyLog log;
    private readonly object gate = new object();
    private readonly Hub hub = new Hub();
    private readonly List<MessageHookChannel> channels = new List<MessageHookChannel>();
    private TcpServer? server;
    private int connectionCount;

    public MessageProxy(IGame game, IProxyLog log)
    {
        this.game = game;
        this.log = log;
    }

    public IPEndPoint Endpoint =>
        (server ?? throw new InvalidOperationException("the proxy isn't started")).Endpoint;

    public int GetConnectionCount()
    {
        return System.Threading.Volatile.Read(ref connectionCount);
    }

    public void Start(IPEndPoint endpoint)
    {
        lock (gate)
        {
            if (server != null)
            {
                throw new InvalidOperationException("the proxy is already started");
            }
            server = new TcpServer(hub, endpoint, Accept);
            hub.Start("greybel proxy hub");
            server.Start();
        }
        log.LogInfo("Proxy - listening on " + Endpoint);
    }

    public void Publish(Message message)
    {
        if (server == null)
        {
            return;
        }
        hub.Post(() =>
        {
            foreach (MessageHookChannel channel in channels)
            {
                try
                {
                    channel.Send(message);
                }
                catch (ChannelException error)
                {
                    // A client of an older protocol minor version doesn't receive newer messages.
                    if (error.Kind != ChannelExceptionKind.Unavailable)
                    {
                        log.LogInfo(
                            "Proxy - "
                                + message.GetMessageType().Name
                                + " isn't sent: "
                                + error.Message
                        );
                    }
                }
            }
        });
    }

    private void Accept(Transport transport)
    {
        var router = new GameRouter(this);
        var channel = new MessageHookChannel(transport, router);
        channels.Add(channel);
        System.Threading.Interlocked.Increment(ref connectionCount);
        channel.OnClose += reason =>
        {
            channels.Remove(channel);
            System.Threading.Interlocked.Decrement(ref connectionCount);
            log.LogInfo("Proxy - a channel closed as " + reason);
            router.DisposeDeploySessions();
            router.DisposeContexts();
        };
    }

    private void Receive(Message message)
    {
        try
        {
            game.Send(message);
        }
        catch (Exception error)
        {
            log.LogError(error);
        }
    }

    public void Dispose()
    {
        lock (gate)
        {
            if (server == null)
            {
                return;
            }
            server.Dispose();
            hub.Post(() =>
            {
                foreach (MessageHookChannel channel in channels.ToArray())
                {
                    channel.Close();
                }
                hub.Stop();
            });
        }
        log.LogInfo("Proxy - stopped");
    }

    private sealed class GameRouter : MessageHookRouter
    {
        private readonly MessageProxy proxy;
        private readonly HashSet<string> deploySessions = new HashSet<string>();
        private readonly HashSet<string> contexts = new HashSet<string>();

        public GameRouter(MessageProxy proxy)
        {
            this.proxy = proxy;
        }

        public override void Notify(Message message)
        {
            switch (message)
            {
                case DeploySessionRpc session:
                    deploySessions.Add(session.SessionId);
                    break;
                case DisposeDeploySessionRpc dispose:
                    deploySessions.Remove(dispose.SessionId);
                    break;
                case CreateContextRpc context:
                    contexts.Add(context.ContextId);
                    break;
                case DisposeContextRpc dispose:
                    contexts.Remove(dispose.ContextId);
                    break;
            }
            proxy.Receive(message);
        }

        /// <summary>The hook ignores a session that already ended.</summary>
        public void DisposeDeploySessions()
        {
            foreach (string session in deploySessions)
            {
                proxy.log.LogInfo(
                    "Proxy - disposing deploy session " + session + " of the closed channel"
                );
                proxy.Receive(new DisposeDeploySessionRpc(session));
            }
            deploySessions.Clear();
        }

        public void DisposeContexts()
        {
            foreach (string context in contexts)
            {
                proxy.log.LogInfo(
                    "Proxy - disposing context " + context + " of the closed channel"
                );
                proxy.Receive(new DisposeContextRpc(context));
            }
            contexts.Clear();
        }
    }
}
