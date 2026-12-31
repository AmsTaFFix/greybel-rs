using System.Collections.Generic;
using System.Threading;
using System.Threading.Tasks;

namespace GreyHackMessageHook
{
    /// <summary>Wait registration and prompt-state checks are atomic.</summary>
    public sealed class PromptSignal
    {
        private const string CloseMessage = "The window closed before the terminal's prompt";

        private readonly object gate = new object();
        private readonly List<TaskCompletionSource<bool>> waits =
            new List<TaskCompletionSource<bool>>();
        private bool hasPrompt;
        private bool isCloseComplete;

        public void Show()
        {
            foreach (TaskCompletionSource<bool> wait in DrainWaits(() => hasPrompt = true))
            {
                wait.TrySetResult(true);
            }
        }

        public void Reset()
        {
            lock (gate)
            {
                hasPrompt = false;
            }
        }

        public void Close()
        {
            foreach (TaskCompletionSource<bool> wait in DrainWaits(() => isCloseComplete = true))
            {
                wait.TrySetException(new System.Exception(CloseMessage));
            }
        }

        /// <param name="timeoutMs"><see cref="Timeout.Infinite"/> disables the timeout.</param>
        public Task Wait(int timeoutMs)
        {
            var wait = new TaskCompletionSource<bool>(
                TaskCreationOptions.RunContinuationsAsynchronously
            );
            lock (gate)
            {
                if (hasPrompt)
                    return Task.CompletedTask;
                if (isCloseComplete)
                    return Task.FromException(new System.Exception(CloseMessage));
                waits.Add(wait);
            }

            if (timeoutMs != Timeout.Infinite)
            {
                Task.Delay(timeoutMs)
                    .ContinueWith(
                        _ =>
                        {
                            bool isActive;
                            lock (gate)
                            {
                                isActive = waits.Remove(wait);
                            }
                            if (isActive)
                            {
                                wait.TrySetException(
                                    new System.TimeoutException(
                                        $"The terminal showed no prompt within {timeoutMs} ms"
                                    )
                                );
                            }
                        },
                        TaskContinuationOptions.ExecuteSynchronously
                    );
            }

            return wait.Task;
        }

        private List<TaskCompletionSource<bool>> DrainWaits(System.Action change)
        {
            lock (gate)
            {
                change();
                var waitCopy = new List<TaskCompletionSource<bool>>(waits);
                waits.Clear();
                return waitCopy;
            }
        }
    }
}
