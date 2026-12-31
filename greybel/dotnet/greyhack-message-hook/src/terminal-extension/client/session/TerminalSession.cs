using System;
using System.Collections;
using System.Collections.Generic;
using System.Diagnostics;
using System.Threading;
using BepInEx;
using NetworkMessages;
using UnityEngine;
#if BEPINEX6
using BepInEx.Unity.Mono;
#endif

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>Created on the network thread; queued work runs on Unity's main thread. Hello starts key capture and snapshots until program exit or a prompt without a request.</summary>
    public sealed class TerminalSession
    {
        private const float LayoutTimeoutSeconds = 2f;
        private const float CancelRepeatSeconds = 1f;
        private const string NoRequestMessage = "the prompt's line has no request";
        private const int PushCheckMilliseconds = 10;

        private readonly int pid;
        private readonly DisplayGroup displays;
        private readonly SceneModel model = new SceneModel();
        private readonly Queue<IEnumerator> queue = new Queue<IEnumerator>();
        private readonly TransactionBuffer transactions = new TransactionBuffer();
        private readonly ImageOffsetReader imageOffsets = new ImageOffsetReader();
        private readonly SnapshotRecorder recorder = new SnapshotRecorder();
        private readonly SnapshotDebounce debounce = new SnapshotDebounce();
        private readonly ResponseMinor responseMinor = new ResponseMinor(CommandBatch.Minor);

        /// <summary>Main thread, in arrival order, as prints and requests are.</summary>
        private readonly LineSequence lineSequence = new LineSequence();

        /// <summary>Guards the debounce, the terminal's state as the last frame read it, and pushes.</summary>
        private readonly object pushSync = new object();
        private TerminalState? frameState;
        private bool isFrameLayoutAnimating;
        private Timer pushTimer;
        private bool isQueueActive;

        private int registration;
        private volatile bool isActive;

        private int requestCount;

        private int cancelCount;

        /// <summary>Main thread, in arrival order: a request arrived after the last prompt without one or return to bash.</summary>
        private bool hasProgramRequest;

        /// <summary>A Ctrl+C sent the server a script cancel while a program made requests, and the program hasn't ended.</summary>
        private bool isScriptCancelled;
        private int scriptCancelCount;

        /// <summary>Caches the response because a snapshot can cause the program to retry its request.</summary>
        private string previousRequestLine;
        private string lastResponse;

        public TerminalSession(int pid, Func<List<ITerminalDisplay>> findDisplays)
        {
            this.pid = pid;
            displays = new DisplayGroup(findDisplays);
            Keyboard = new TerminalKeyboard(recorder);
        }

        public TerminalKeyboard Keyboard { get; }

        public bool HasInputCapture()
        {
            return isActive || Volatile.Read(ref requestCount) > 0;
        }

        /// <summary>On the network thread; prevents subsequent pushes until the request completes.</summary>
        public void OpenRequest()
        {
            Interlocked.Increment(ref requestCount);
        }

        /// <summary>On the network thread.</summary>
        public void StopSnapshots()
        {
            isActive = false;
        }

        public void QueueOutput(
            TerminalOutput output,
            bool replace,
            bool measure,
            long decodeMicroseconds,
            bool hasTruncation
        )
        {
            Enqueue(Show(output, replace, measure, decodeMicroseconds, hasTruncation));
        }

        public void QueueRequest(string line)
        {
            hasProgramRequest = true;
            if (isScriptCancelled)
            {
                Interlocked.Decrement(ref requestCount);
                ThreadingHelper.Instance.StartCoroutine(RepeatCancel(scriptCancelCount));
                return;
            }
            Enqueue(Respond(line, cancelCount));
        }

        public void QueueEndRegistration()
        {
            EndScriptCancel();
            Enqueue(CreateStep(EndRegistration));
        }

        public void QueueEndProgram()
        {
            EndScriptCancel();
            Enqueue(CreateStep(EndProgram));
        }

        /// <summary>Ctrl+C ends the program: the requests that arrived before get no response, which could reach bash.</summary>
        public void CancelRequests()
        {
            cancelCount++;
            EndRegistration();
        }

        /// <summary>
        /// The server ends a program waiting in <c>user_input</c> at a script cancel. A cancel that arrives while the
        /// program runs only sets a stop flag, and the program's next <c>user_input</c> clears it when it gets its
        /// text, so the program would continue; later requests get no response, and the cancel repeats.
        /// </summary>
        public void CancelScript()
        {
            if (!hasProgramRequest)
            {
                return;
            }
            isScriptCancelled = true;
            scriptCancelCount++;
        }

        public void ClearLines()
        {
            displays.Apply(display => display.ClearLines());
        }

        public void Dispose()
        {
            isActive = false;
            StopPushTimer();
            isScriptCancelled = false;
            transactions.Clear();
            imageOffsets.Clear();
            model.Clear();
            displays.Release();
        }

        private void Enqueue(IEnumerator step)
        {
            queue.Enqueue(step);
            if (isQueueActive)
            {
                return;
            }
            isQueueActive = true;
            ThreadingHelper.Instance.StartCoroutine(DrainQueue());
        }

        private IEnumerator DrainQueue()
        {
            while (queue.Count > 0)
            {
                IEnumerator step = queue.Dequeue();
                // Stepping each step directly, not as a nested coroutine, runs a print that never waits within the
                // frame it arrives in.
                while (step.MoveNext())
                {
                    yield return step.Current;
                }
            }
            isQueueActive = false;
        }

        private static IEnumerator CreateStep(Action action)
        {
            action();
            yield break;
        }

        private IEnumerator Show(
            TerminalOutput output,
            bool replace,
            bool measure,
            long decodeMicroseconds,
            bool hasTruncation
        )
        {
            if (hasTruncation)
            {
                recorder.RecordTruncation();
            }

            long extensionMicroseconds = decodeMicroseconds;
            if (replace && output.Segments[0].Command != null)
            {
                AddText("", true);
                replace = false;
            }
            int batch = 0;
            for (int index = 0; index < output.Segments.Count; index++)
            {
                batch = StartBatches(output, batch, index);
                TerminalSegment segment = output.Segments[index];
                if (segment.Command == null)
                {
                    AddText(segment.Text, replace);
                    replace = false;
                    continue;
                }
                long commandStart = measure ? Stopwatch.GetTimestamp() : 0;
                ReadCommand(segment);
                if (measure)
                {
                    extensionMicroseconds +=
                        (Stopwatch.GetTimestamp() - commandStart) * 1000000L / Stopwatch.Frequency;
                }
            }
            StartBatches(output, batch, output.Segments.Count);
            if (measure)
            {
                ContextRegistry
                    .GetContextByPid(pid)
                    ?.Terminal.AddExtensionTime(
                        extensionMicroseconds,
                        output.CommandCharacterCount,
                        output.ShowCount
                    );
            }
            yield break;
        }

        private int StartBatches(TerminalOutput output, int batch, int index)
        {
            while (batch < output.BatchStarts.Count && output.BatchStarts[batch] == index)
            {
                imageOffsets.StartBatch();
                uint missingLineCount = lineSequence.Read(output.BatchSequences[batch]);
                if (missingLineCount > 0)
                {
                    recorder.RecordMissingLines(missingLineCount);
                }
                batch++;
            }
            return batch;
        }

        private void ReadCommand(TerminalSegment segment)
        {
            Command command;
            try
            {
                command = imageOffsets.Read(segment.Command);
            }
            catch (TerminalCommandException error)
            {
                RecordFailure(segment.Index, segment.Command, error);
                return;
            }
            if (command != null)
            {
                RunCommand(command, segment.Index);
            }
        }

        /// <summary>Responds in the arrival frame unless a window animation changes layout.</summary>
        private IEnumerator Respond(string line, int requestCancelCount)
        {
            recorder.ShowPrompt();
            string response = line == previousRequestLine ? lastResponse : null;
            if (response == null)
            {
                Response result = null;
                responseMinor.ReadLine(line);
                List<CommandBatch.Result> commands = CommandBatch.ReadCommands(line);
                for (int index = 0; index < commands.Count; index++)
                {
                    Command command = commands[index].Command;
                    if (command == null)
                    {
                        result = new Response.Error(
                            CommandBatch.DescribeFailure(index, null, commands[index].Error)
                        );
                        break;
                    }
                    switch (command)
                    {
                        case Command.Hello _:
                            lineSequence.Start();
                            Canvas.ForceUpdateCanvases();
                            TerminalState helloState = ReadFrameState();
                            if (!isActive)
                            {
                                registration++;
                                isActive = true;
                                ThreadingHelper.Instance.StartCoroutine(
                                    PushSnapshots(registration)
                                );
                                StartPushTimer(registration);
                            }
                            recorder.SetSections(SnapshotSectionSet.All);
                            result = recorder.CreateSnapshot(
                                helloState,
                                TerminalClock.Milliseconds
                            );
                            break;
                        case Command.Size _:
                        case Command.TextSize _:
                            float deadline = Time.realtimeSinceStartup + LayoutTimeoutSeconds;
                            while (
                                displays.IsMaximizeAnimating()
                                && Time.realtimeSinceStartup < deadline
                            )
                            {
                                yield return null;
                            }
                            Canvas.ForceUpdateCanvases();
                            result = CreateSize(command);
                            break;
                        default:
                            TransactionResult transaction = RunCommand(command, index);
                            if (command is Command.Commit && transaction != null)
                            {
                                result = new Response.Transaction(transaction);
                            }
                            break;
                    }
                }
                response = CommandBatch.WriteResponse(
                    result ?? new Response.Error(NoRequestMessage),
                    responseMinor.Minor
                );
            }
            if (cancelCount == requestCancelCount)
            {
                HiddenPromptTable.SendInput(pid, response);
            }
            previousRequestLine = line;
            lastResponse = response;
            recorder.FinishPrompt();
            Interlocked.Decrement(ref requestCount);
            PushAfterResponse();
        }

        /// <summary>
        /// After the refused request the program still waits in <c>user_input</c>. The server sends the program's
        /// return to bash at once if the cancel arrived while the program waited; otherwise the cancel is sent again.
        /// </summary>
        private IEnumerator RepeatCancel(int requestScriptCancelCount)
        {
            yield return new WaitForSecondsRealtime(CancelRepeatSeconds);
            if (isScriptCancelled && scriptCancelCount == requestScriptCancelCount)
            {
                Proxy
                    .GetPlayerClient()
                    ?.SendData(new MessageServer(IdServer.CancelScriptServerRpc, pid));
            }
        }

        private void EndScriptCancel()
        {
            hasProgramRequest = false;
            isScriptCancelled = false;
        }

        /// <summary>
        /// Grey Hack empties a program's pending input at its next <c>user_input</c>, so a debounced snapshot that
        /// arrives while the program runs between requests is lost unless <c>poll_input</c> reads it first. Written
        /// directly after a response, it arrives before the program continues.
        /// </summary>
        private void PushAfterResponse()
        {
            if (!isActive || Volatile.Read(ref requestCount) > 0)
            {
                return;
            }
            TerminalState state = ReadFrameState();
            lock (pushSync)
            {
                if (!isFrameLayoutAnimating && recorder.HasPush(state))
                {
                    Push(state, TerminalClock.Milliseconds);
                }
            }
        }

        private IEnumerator PushSnapshots(int pushRegistration)
        {
            while (isActive && registration == pushRegistration)
            {
                ReadFrameState();
                PushIfDue();
                yield return null;
            }
        }

        /// <summary>
        /// Frames can be a second or more apart, as on macOS while the game's window is behind other windows, so key
        /// changes are also pushed between frames, with the state of the last frame.
        /// </summary>
        private void StartPushTimer(int pushRegistration)
        {
            StopPushTimer();
            pushTimer = new Timer(
                _ =>
                {
                    if (!isActive || Volatile.Read(ref registration) != pushRegistration)
                    {
                        return;
                    }
                    try
                    {
                        PushIfDue();
                    }
                    catch (Exception error)
                    {
                        Logger.LogError(error);
                    }
                },
                null,
                PushCheckMilliseconds,
                PushCheckMilliseconds
            );
        }

        private void StopPushTimer()
        {
            Interlocked.Exchange(ref pushTimer, null)?.Dispose();
        }

        /// <summary>Unity's main thread.</summary>
        private TerminalState ReadFrameState()
        {
            TerminalState state = ReadState();
            bool isAnimating = displays.IsMaximizeAnimating();
            lock (pushSync)
            {
                frameState = state;
                isFrameLayoutAnimating = isAnimating;
            }
            return state;
        }

        /// <summary>Any thread.</summary>
        private void PushIfDue()
        {
            lock (pushSync)
            {
                if (!isActive || !frameState.HasValue)
                {
                    return;
                }
                TerminalState state = frameState.Value;
                uint time = TerminalClock.Milliseconds;
                bool canPush = !isFrameLayoutAnimating && Volatile.Read(ref requestCount) == 0;
                if (
                    debounce.IsDue(
                        recorder.ChangeCount,
                        state,
                        canPush && recorder.HasPush(state),
                        time
                    )
                )
                {
                    Push(state, time);
                }
            }
        }

        /// <summary>Inside a lock of <see cref="pushSync"/>.</summary>
        private void Push(TerminalState state, uint time)
        {
            Response.Snapshot snapshot = recorder.TakePush(state, time);
            if (snapshot == null)
            {
                return;
            }
            HiddenPromptTable.SendInput(
                pid,
                CommandBatch.WriteResponse(snapshot, responseMinor.Minor)
            );
            debounce.Reset();
        }

        private void EndRegistration()
        {
            isActive = false;
            StopPushTimer();
            responseMinor.Reset();
            lineSequence.End();
            Keyboard.ReleaseKeys();
            previousRequestLine = null;
            lastResponse = null;
        }

        private void EndProgram()
        {
            EndRegistration();
            transactions.Clear();
            imageOffsets.Clear();
            model.Clear();
            RegionLayout regionLayout = model.GetRegionLayout();
            displays.Apply(display => display.ShowRegion(regionLayout, false));
        }

        private TransactionResult RunCommand(Command command, int index)
        {
            TimeSpan now = TerminalClock.Now;
            TransactionResult timeoutResult = transactions.Expire(now);
            if (timeoutResult != null)
            {
                recorder.RecordTransaction(timeoutResult, TerminalClock.Milliseconds);
            }

            TransactionStep step = transactions.Receive(command, now, model.GetMemory());
            switch (step.Kind)
            {
                case TransactionStepKind.Apply:
                    return Apply(step);
                case TransactionStepKind.Report:
                    recorder.RecordTransaction(step.Result, TerminalClock.Milliseconds);
                    return step.Result;
                case TransactionStepKind.Collect:
                    return null;
            }
            try
            {
                Execute(command);
            }
            catch (TerminalCommandException error)
            {
                RecordFailure(index, command, error);
            }
            return null;
        }

        /// <summary>No yields, so all commands render in one frame.</summary>
        private TransactionResult Apply(TransactionStep step)
        {
            var failures = new List<Failure>();
            for (int index = 0; index < step.Commands.Count; index++)
            {
                Command command = step.Commands[index];
                try
                {
                    Execute(command);
                }
                catch (TerminalCommandException error)
                {
                    failures.Add(new Failure(CommandBatch.GetIndex(command)));
                    RecordFailure(index, command, error);
                }
            }

            TransactionResult result = step.Result;
            var report = new TransactionResult(
                result.Transaction,
                result.Status,
                result.ArrivalCount,
                failures
            );
            recorder.RecordTransaction(report, TerminalClock.Milliseconds);
            return report;
        }

        private void RecordFailure(int index, Command command, TerminalCommandException error)
        {
            recorder.RecordFailure(CommandBatch.GetIndex(command), TerminalClock.Milliseconds);
            AddText(CommandBatch.DescribeFailure(index, command, error), false);
        }

        private void Execute(Command command)
        {
            switch (command)
            {
                case Command.Hello _:
                case Command.Size _:
                case Command.TextSize _:
                    break;
                case Command.Resize resize:
                    displays.Apply(display =>
                        display.Resize(ToInt(resize.Width), ToInt(resize.Height))
                    );
                    break;
                case Command.Maximize _:
                    displays.Apply(display => display.SetMaximization(true));
                    break;
                case Command.Restore _:
                    displays.Apply(display => display.SetMaximization(false));
                    break;
                case Command.Move move:
                    displays.Apply(display => display.Move(move.X, move.Y));
                    break;
                case Command.Title title:
                    displays.Apply(display =>
                        display.SetTitle(TerminalOutput.ToSingleLine(title.Text))
                    );
                    break;
                case Command.RemoveLines remove:
                    displays.Apply(display => display.RemoveLines(ToInt(remove.Count)));
                    break;
                case Command.ReplaceLine replace:
                    displays.Apply(display =>
                        display.ReplaceLine(ToInt(replace.Index), replace.Text)
                    );
                    break;
                case Command.ScrollLock scroll:
                    displays.Apply(display => display.SetScrollLock(scroll.IsLocked));
                    break;
                case Command.SetSnapshotSections set:
                    recorder.SetSections(new SnapshotSectionSet(set.Sections));
                    break;
                default:
                    if (model.Apply(command))
                    {
                        RegionLayout regionLayout = model.GetRegionLayout();
                        bool hasNewFrame = command is Command.Show;
                        displays.Apply(display => display.ShowRegion(regionLayout, hasNewFrame));
                    }
                    break;
            }
        }

        private void AddText(string text, bool replace)
        {
            displays.Apply(display => display.AddText(text, replace));
        }

        private Response.Size CreateSize(Command command)
        {
            Vector2Int size;
            uint request;
            if (command is Command.Size sizeRequest)
            {
                size = displays.GetSize();
                request = sizeRequest.Request;
            }
            else
            {
                size = displays.GetTextSize();
                request = ((Command.TextSize)command).Request;
            }
            return new Response.Size(request, ToUint(size.x), ToUint(size.y));
        }

        private TerminalState ReadState()
        {
            Vector2Int size = displays.GetSize();
            Vector2Int textSize = displays.GetTextSize();
            return new TerminalState(
                ToUint(size.x),
                ToUint(size.y),
                ToUint(textSize.x),
                ToUint(textSize.y),
                model.GetDock(),
                (uint)Math.Min(model.GetMemory(), uint.MaxValue)
            );
        }

        private static int ToInt(uint value)
        {
            return value > int.MaxValue ? int.MaxValue : (int)value;
        }

        private static uint ToUint(int value)
        {
            return value < 0 ? 0u : (uint)value;
        }
    }
}
