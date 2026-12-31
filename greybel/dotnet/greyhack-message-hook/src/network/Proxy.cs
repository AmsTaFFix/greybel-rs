using System;
using System.Collections.Generic;
using System.Net;
using System.Threading;
using System.Threading.Tasks;
using GreyHackMessageHook.Game;
using GreyHackMessageHook.Protocol;
using Typeport.Duplex;

namespace GreyHackMessageHook
{
    public delegate bool MessageFilter(Message message);

    public delegate void MessageReceivedEventHandler(Message message);

    internal class MessageWait
    {
        public MessageFilter IsMatch { get; set; }
        public TaskCompletionSource<Message> TaskCompletionSource { get; set; }
    }

    public static class Proxy
    {
        public static readonly Converter Converter = new Converter();

        static readonly object gate = new object();
        static MessageProxy proxy = null;
        static PlayerClient playerClient = null;
        static readonly SessionChangeReporter sessionChangeReporter = new SessionChangeReporter(
            Publish
        );

        static readonly object waitGate = new object();
        static readonly List<MessageWait> messageWaits = new List<MessageWait>();

        public static event MessageReceivedEventHandler ReceiveMessage;

        static Proxy()
        {
            ReceiveMessage += ProcessMessageWaits;
        }

        public static void SetPlayerClient(PlayerClient client)
        {
            playerClient = client;
            sessionChangeReporter.Report(ResponseFactory.CreateSessionChange());
        }

        public static void ResetPlayerClient()
        {
            playerClient = null;
            sessionChangeReporter.Report(ResponseFactory.CreateSessionChange());
        }

        public static PlayerClient GetPlayerClient()
        {
            return playerClient;
        }

        public static void RegisterMessageListener(MessageReceivedEventHandler handler)
        {
            ReceiveMessage += handler;
        }

        public static void UnregisterMessageListener(MessageReceivedEventHandler handler)
        {
            ReceiveMessage -= handler;
        }

        /// <summary>Message matching starts before this method returns.</summary>
        public static Task<Message> WaitForMessage(
            MessageFilter filter,
            CancellationToken cancellationToken = default
        )
        {
            var tcs = new TaskCompletionSource<Message>();
            var messageWait = new MessageWait { IsMatch = filter, TaskCompletionSource = tcs };

            lock (waitGate)
            {
                messageWaits.Add(messageWait);
            }

            if (cancellationToken.CanBeCanceled)
            {
                cancellationToken.Register(() =>
                {
                    RemoveWait(messageWait);
                    tcs.TrySetCanceled();
                });
            }

            return tcs.Task;
        }

        /// <returns>The matching message, or null after the timeout.</returns>
        public static async Task<Message> WaitForMessage(MessageFilter filter, int timeoutMs)
        {
            using (var cts = new CancellationTokenSource(timeoutMs))
            {
                try
                {
                    return await WaitForMessage(filter, cts.Token);
                }
                catch (OperationCanceledException)
                {
                    return null;
                }
            }
        }

        /// <summary>
        /// Registers <paramref name="filter"/> before invoking <paramref name="send"/> because Grey Hack can reply
        /// synchronously.
        /// </summary>
        /// <returns>The reply, or null after the timeout.</returns>
        public static Task<Message> Request(Action send, MessageFilter filter, int timeoutMs)
        {
            Task<Message> reply = WaitForMessage(filter, timeoutMs);
            send();
            return reply;
        }

        public static Message Decode(RawMessage raw)
        {
            try
            {
                return Converter.Decode(raw, Role.Provider);
            }
            catch (Exception error)
            {
                Logger.Log("Proxy - game message " + raw.Id + " doesn't convert");
                Logger.LogError(error);
                return null;
            }
        }

        /// <summary>
        /// Filters can deliver messages recursively; iterate over a snapshot so nested deliveries see the other waits.
        /// </summary>
        private static void ProcessMessageWaits(Message message)
        {
            MessageWait[] waits;
            lock (waitGate)
            {
                waits = messageWaits.ToArray();
            }

            foreach (MessageWait messageWait in waits)
            {
                try
                {
                    if (!messageWait.IsMatch(message))
                    {
                        continue;
                    }
                }
                catch (Exception ex)
                {
                    RemoveWait(messageWait);
                    messageWait.TaskCompletionSource.TrySetException(ex);
                    continue;
                }

                RemoveWait(messageWait);
                messageWait.TaskCompletionSource.TrySetResult(message);
            }
        }

        private static void RemoveWait(MessageWait messageWait)
        {
            lock (waitGate)
            {
                messageWaits.Remove(messageWait);
            }
        }

        /// <summary>Publishes before notifying listeners so their responses follow the message.</summary>
        internal static void Deliver(Message message)
        {
            Publish(message);
            ReceiveMessage?.Invoke(message);
        }

        internal static void Publish(Message message)
        {
            proxy?.Publish(message);
        }

        public static void Start()
        {
            lock (gate)
            {
                if (proxy != null)
                {
                    Logger.Log("Proxy - Proxy is already running...");
                    return;
                }
                proxy = new MessageProxy(new PlayerClientGame(), new ProxyLog());
                proxy.Start(new IPEndPoint(IPAddress.Loopback, Plugin.Port.Value));
            }
        }

        public static void Stop()
        {
            lock (gate)
            {
                proxy?.Dispose();
                proxy = null;
            }
        }

        /// <summary>The listener's address, or "nothing" before the game's menu starts it.</summary>
        public static string GetEndpoint()
        {
            MessageProxy current = proxy;
            return current == null ? "nothing" : current.Endpoint.ToString();
        }

        public static int GetConnectionCount()
        {
            return proxy?.GetConnectionCount() ?? 0;
        }

        private sealed class ProxyLog : IProxyLog
        {
            public void LogInfo(string message)
            {
                Logger.Log(message);
            }

            public void LogError(Exception error)
            {
                Logger.LogError(error);
            }
        }
    }
}
