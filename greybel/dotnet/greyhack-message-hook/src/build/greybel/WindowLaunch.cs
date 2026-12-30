using System;
using System.Collections.Generic;
using System.Threading;
using System.Threading.Tasks;
using BepInEx;
using GreyHackMessageHook.Protocol.Provider;
using Typeport.Duplex;
#if BEPINEX6
using BepInEx.Unity.Mono;
#endif

namespace GreyHackMessageHook
{
    /// <summary>
    /// Grey Hack can reply, open the window, and show the prompt before the launch call returns; the window can also
    /// open before its reply. Dispose after the window's handler starts listening.
    /// </summary>
    public sealed class WindowLaunch : IDisposable
    {
        private const int NoPid = int.MinValue;

        private readonly object gate = new object();
        private readonly int bashPid;
        private readonly Action<Ventana> hide;
        private readonly TaskCompletionSource<Message> reply = new TaskCompletionSource<Message>(
            TaskCreationOptions.RunContinuationsAsynchronously
        );
        private readonly TaskCompletionSource<Ventana> window = new TaskCompletionSource<Ventana>(
            TaskCreationOptions.RunContinuationsAsynchronously
        );

        private readonly Dictionary<int, Ventana> earlyWindows = new Dictionary<int, Ventana>();
        private readonly HashSet<int> promptPids = new HashSet<int>();
        private int pid = NoPid;

        /// <param name="hide">Runs on Unity's main thread; null makes the window visible.</param>
        public WindowLaunch(int bashPid, Action<Ventana> hide)
        {
            this.bashPid = bashPid;
            this.hide = hide;
            WindowHandler.AddNewWindowListener(ReadWindow);
            Proxy.RegisterMessageListener(ReadMessage);
        }

        public async Task<Ventana> Run(Action launch, int timeoutMs)
        {
            launch();

            Message candidate = await WaitWithTimeout(reply.Task, timeoutMs);
            if (candidate == null)
            {
                throw new Exception("Timeout waiting for open window candidate");
            }
            if (candidate is CloseConnectionClientRpc closeConnection)
            {
                throw new Exception("Failed to open command: " + closeConnection.Message);
            }
            if (!(candidate is SendCommandClientRpc command))
            {
                throw new Exception("Unexpected candidate when opening command");
            }

            Ventana programWindow = await WaitWithTimeout(window.Task, timeoutMs);
            if (programWindow is null)
            {
                throw new TimeoutException(
                    $"Timeout waiting for window with PID {command.Pid} after {timeoutMs}ms"
                );
            }
            return programWindow;
        }

        public bool HasPrompt(int windowPid)
        {
            lock (gate)
            {
                return promptPids.Contains(windowPid);
            }
        }

        public void Dispose()
        {
            WindowHandler.RemoveNewWindowListener(ReadWindow);
            Proxy.UnregisterMessageListener(ReadMessage);
        }

        /// <summary>On the network thread.</summary>
        private void ReadMessage(Message message)
        {
            Ventana earlyWindow = null;
            lock (gate)
            {
                if (message is InputSentClientRpc input)
                {
                    promptPids.Add(input.WindowPid);
                    return;
                }
                if (reply.Task.IsCompleted || !IsCandidate(message))
                {
                    return;
                }
                reply.TrySetResult(message);
                if (message is SendCommandClientRpc command)
                {
                    pid = command.Pid;
                    earlyWindows.TryGetValue(pid, out earlyWindow);
                    earlyWindows.Clear();
                }
            }

            if (earlyWindow is null)
            {
                return;
            }
            if (hide != null)
            {
                ThreadingHelper.Instance.StartSyncInvoke(() => hide(earlyWindow));
            }
            window.TrySetResult(earlyWindow);
        }

        /// <summary>On Unity's main thread.</summary>
        private void ReadWindow(Ventana newWindow)
        {
            int newPid = newWindow.GetPID();
            lock (gate)
            {
                if (window.Task.IsCompleted)
                {
                    return;
                }
                if (pid == NoPid)
                {
                    earlyWindows[newPid] = newWindow;
                    return;
                }
                if (newPid != pid)
                {
                    return;
                }
            }

            hide?.Invoke(newWindow);
            window.TrySetResult(newWindow);
        }

        private bool IsCandidate(Message message)
        {
            return (
                    message is SendCommandClientRpc
                    || message is CloseConnectionClientRpc
                    || message is SendOutputClientRpc
                    || message is FailedDiskClientRpc
                    || message is FailedProcessClientRpc
                    || message is CloseProgramClientRpc
                ) && Proxy.Converter.GetWindowPids(message).Contains(bashPid);
        }

        private static async Task<T> WaitWithTimeout<T>(Task<T> task, int timeoutMs)
            where T : class
        {
            using (var cts = new CancellationTokenSource())
            {
                Task first = await Task.WhenAny(task, Task.Delay(timeoutMs, cts.Token));
                cts.Cancel();
                return first == task ? await task : null;
            }
        }
    }
}
