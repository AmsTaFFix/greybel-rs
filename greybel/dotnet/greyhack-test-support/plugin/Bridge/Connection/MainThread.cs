using System;
using System.Threading;
using System.Threading.Tasks;
using GreyHackTestSupport.Protocol.Provider;

namespace GreyHackTestSupport.Plugin.Bridge.Connection;

/// <summary>Game APIs are not thread-safe, so requests run on the game main thread.</summary>
internal sealed class MainThread(SynchronizationContext context)
{
    public void Respond(Requester requester, Func<Reply> operation)
    {
        Post(requester, () => requester.Reply(operation()));
    }

    public void Post(Requester requester, Action action)
    {
        Run(action, requester.Fail);
    }

    public void Post(Requester requester, Func<Task> action)
    {
        context.Post(
            async _ =>
            {
                try
                {
                    await action();
                }
                catch (Exception error)
                {
                    requester.Fail(error);
                }
            },
            null
        );
    }

    public void Post(Action action)
    {
        Run(action, error => UnityEngine.Debug.LogError("GreyHackTestSupport - " + error));
    }

    private void Run(Action action, Action<Exception> fail)
    {
        try
        {
            context.Post(
                _ =>
                {
                    try
                    {
                        action();
                    }
                    catch (Exception error)
                    {
                        fail(error);
                    }
                },
                null
            );
        }
        catch (Exception error)
        {
            fail(error);
        }
    }
}
