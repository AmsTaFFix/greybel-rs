using System;
using System.Threading.Tasks;
using GreyHackTestSupport.Plugin.Bridge.Connection;
using GreyHackTestSupport.Plugin.Bridge.Game;
using GreyHackTestSupport.Plugin.Patches;
using GreyHackTestSupport.Protocol.Provider;

namespace GreyHackTestSupport.Plugin.Bridge.Fixtures;

/// <summary>
/// Restarts the computer as the game's <c>ComputerIntrinsics.reboot</c> does from a connected terminal.
/// </summary>
internal sealed class RebootFixture(MainThread main, Player player)
{
    private static readonly TimeSpan RestartTime = TimeSpan.FromSeconds(120);

    /// <summary>
    /// The client's terminal restart requests the computer's start mode from the server
    /// (<c>PlayerHelperServer.CheckIniErrorServerRpc</c>).
    /// </summary>
    public void Restart(Requester requester, RebootPlayerRpc request)
    {
        main.Post(
            requester,
            async () =>
            {
                TaskCompletionSource<bool> completion = new TaskCompletionSource<bool>(
                    TaskCreationOptions.RunContinuationsAsynchronously
                );
                Action signalReady = () => completion.TrySetResult(true);

                if (request.SafeMode)
                {
                    RebootPatch.NotifySafeModeReady += signalReady;
                }
                else
                {
                    RebootPatch.NotifyDesktopReady += signalReady;
                }

                try
                {
                    player.Computer.Reboot(request.SafeMode, -1);
                    (
                        InternalBash.Singleton
                        ?? throw new InvalidOperationException("The desktop isn't loaded")
                    ).RebootSystem(false, true, request.SafeMode);

                    if (
                        await Task.WhenAny(completion.Task, Task.Delay(RestartTime))
                        != completion.Task
                    )
                    {
                        throw new InvalidOperationException(
                            "The game didn't start the player's computer again"
                        );
                    }

                    requester.Reply(new Reply.Application());
                }
                finally
                {
                    RebootPatch.NotifySafeModeReady -= signalReady;
                    RebootPatch.NotifyDesktopReady -= signalReady;
                }
            }
        );
    }

    /// <summary>The message hook reports the disconnection with <c>SessionChangeRpc</c>.</summary>
    public void ReturnToBios(Requester requester) =>
        main.Post(
            requester,
            () =>
            {
                PlayerClient.Singleton.Disconnect();
                requester.Reply(new Reply.Application());
            }
        );
}
