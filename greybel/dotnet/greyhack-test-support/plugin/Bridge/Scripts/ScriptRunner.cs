using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Linq;
using System.Threading.Tasks;
using GreyHackMessageHook;
using GreyHackMessageHook.Greybel;
using GreyHackTestSupport.Plugin.Bridge.Connection;
using GreyHackTestSupport.Plugin.Bridge.Game;
using GreyHackTestSupport.Protocol.Provider;
using GameProtocol = GreyHackMessageHook.Protocol.Provider;

namespace GreyHackTestSupport.Plugin.Bridge.Scripts;

internal sealed class ScriptRunner(MainThread main, Player player)
{
    private const int NoTerminal = -1;

    private readonly Dictionary<string, Execution> executions = new Dictionary<string, Execution>();
    private readonly Dictionary<string, PairExecution> pairs =
        new Dictionary<string, PairExecution>();

    public void Execute(Requester requester, ExecuteRpc request)
    {
        main.Post(
            requester,
            () =>
                Start(
                    CreateId(),
                    new Execution { Requester = requester },
                    request.Basepath,
                    request.Filepath,
                    request.ProgramName,
                    request.Source,
                    player.Computer
                )
        );
    }

    public void CaptureMirror(Requester requester, CaptureMirrorRpc request)
    {
        main.Post(
            requester,
            () =>
                Start(
                    CreateId(),
                    new Execution { Requester = requester, Capture = request },
                    "/",
                    "/capture.src",
                    "capture.src",
                    request.Source,
                    player.Computer
                )
        );
    }

    public void ExecuteInTerminal(Requester requester, ExecuteInTerminalRpc request)
    {
        main.Post(
            requester,
            () =>
            {
                Computer host = player.Computer;
                int terminal = request.SafeTerminal
                    ? FindSafeTerminal(host)
                    : host.AddProcess(
                        "Terminal",
                        player.User,
                        Computer.GetRamUsage("Terminal"),
                        isScript: false,
                        isTerminal: true,
                        host.GetID(),
                        -1,
                        isProtected: false
                    );

                if (terminal == NoTerminal)
                {
                    throw new InvalidOperationException(
                        "The player's computer runs no safe-mode terminal"
                    );
                }

                Execution execution = new Execution
                {
                    Requester = requester,
                    OwnedTerminal = request.SafeTerminal ? NoTerminal : terminal,
                };

                Start(
                    CreateId(),
                    execution,
                    request.Basepath,
                    request.Filepath,
                    request.ProgramName,
                    request.Source,
                    host,
                    terminal
                );
            }
        );
    }

    public void ExecuteInteractive(Requester requester, ExecuteInteractiveRpc request)
    {
        main.Post(
            requester,
            () =>
                Start(
                    CreateId(),
                    new Execution
                    {
                        Requester = requester,
                        Inputs = new Queue<string>(request.Inputs),
                    },
                    request.Basepath,
                    request.Filepath,
                    request.ProgramName,
                    request.Source,
                    player.Computer
                )
        );
    }

    public void ExecuteUntilInput(Requester requester, ExecuteUntilInputRpc request)
    {
        main.Post(
            requester,
            () =>
                Start(
                    CreateId(),
                    new Execution { Requester = requester, Pauses = true },
                    request.Basepath,
                    request.Filepath,
                    request.ProgramName,
                    request.Source,
                    player.Computer
                )
        );
    }

    public void ExecutePair(Requester requester, ExecutePairRpc request)
    {
        main.Post(
            requester,
            () =>
            {
                string pairId = CreateId();
                pairs.Add(pairId, new PairExecution { Requester = requester });
                Computer host = player.Computer;
                foreach (
                    (bool first, string source) in new[]
                    {
                        (true, request.FirstSource),
                        (false, request.SecondSource),
                    }
                )
                {
                    Start(
                        pairId + (first ? "a" : "b"),
                        new Execution { PairId = pairId, First = first },
                        request.Basepath,
                        request.Filepath,
                        request.ProgramName,
                        source,
                        host
                    );
                }
            }
        );
    }

    public void SendInput(Requester requester, string input)
    {
        main.Post(
            requester,
            () =>
            {
                Execution execution =
                    executions.Values.FirstOrDefault(entry => entry.InputRequest != null)
                    ?? throw new InvalidOperationException("No script waits for input");

                GameProtocol.InputSentClientRpc request = execution.InputRequest;
                execution.InputRequest = null;
                execution.Requester = requester;
                player.Server.greyScriptHelper.InputUserServerRpc(
                    CompressString.StringCompressor.Zip(input),
                    request.WindowPid
                );
                if (request.AnyKey)
                {
                    execution.Output.Print(input, false);
                }
            }
        );
    }

    /// <summary>
    /// Output and completion can arrive before the PID is available: contexts start inside
    /// <c>ContextRegistry.CreateContext</c>.
    /// </summary>
    public void Handle(Typeport.Duplex.Message message)
    {
        switch (message)
        {
            case GameProtocol.InputSentClientRpc input
                when FindExecution(input.WindowPid) is Execution { Pauses: true } execution:
                execution.InputRequest = input;
                execution.Requester.Reply(new Reply.InputRequest());
                break;
            case GameProtocol.InputSentClientRpc input:
                string inputText = SendQueuedInput(input.WindowPid);
                if (inputText != null && input.AnyKey)
                {
                    FindExecution(input.WindowPid)?.Output.Print(inputText, false);
                }
                break;
            case GameProtocol.SetPollInputModeClientRpc poll when poll.Enabled:
                int pollPid = poll.WindowPid;
                Task.Run(async () =>
                {
                    await Task.Delay(100);
                    main.Post(() => SendQueuedInput(pollPid));
                });
                break;
            case GameProtocol.PrintSentClientRpc print:
                FindExecution(print.WindowPid)
                    ?.Output.Print(
                        CompressString.StringCompressor.Unzip(print.ZipOutput),
                        print.ReplaceText
                    );
                break;
            case GameProtocol.ClearScreenClientRpc clear:
                FindExecution(clear.TerminalPid)?.Output.Clear();
                break;
            case GameProtocol.ContextCompletionRpc contextEnd
                when executions.Remove(contextEnd.ContextId, out Execution execution):
                // ContextRegistry.Finish sends this only after its teardown has saved the computer.
                if (execution.Capture != null)
                {
                    FinishCapture(execution, contextEnd.IsFailed);
                }
                else
                {
                    Finish(
                        execution,
                        new ExecutionResultReply(execution.Output.ToString(), contextEnd.IsFailed)
                    );
                }
                break;
        }
    }

    private void Start(
        string id,
        Execution execution,
        string basepath,
        string filepath,
        string programName,
        string source,
        Computer host,
        int? terminal = null
    )
    {
        executions.Add(id, execution);
        int terminalPid = terminal ?? FindSafeTerminal(host);
        try
        {
            ContextRegistry.CreateContext(
                id,
                false,
                player.Server,
                basepath,
                filepath,
                programName,
                source,
                null,
                true,
                new List<string>(),
                host,
                new List<GreyHackMessageHook.Payloads.Breakpoint>(),
                player.User,
                printsCallStack: false,
                safeTerminal: HasProtectedTerminal(host, terminalPid)
            );
        }
        catch
        {
            executions.Remove(id);
            CloseOwnedTerminal(execution);
            throw;
        }
        ContextRegistry.ContextProcess process = ContextRegistry.GetContext(id);
        if (process == null)
        {
            // A very short program can finish before CreateContext returns; its completion message still resolves the
            // execution.
            return;
        }

        execution.Pid = process.Pid;
    }

    private static int FindSafeTerminal(Computer host)
    {
        Computer.Proceso terminal = host.GetProcesos()
            .FirstOrDefault(process =>
                process.isProtected
                && process.isTerminal
                && process.nombreProceso == "Terminal-safemode"
            );

        return terminal?.PID ?? NoTerminal;
    }

    /// <summary>
    /// The game passes <c>Proceso.isProtected</c> as <c>GreyInterpreter.isSafeTerminal</c>
    /// (<c>GreyScriptHelperServer.PrepareTerminalServerRpc</c>).
    /// </summary>
    private static bool HasProtectedTerminal(Computer host, int terminalPid)
    {
        return terminalPid != NoTerminal && host.GetProceso(terminalPid)?.isProtected == true;
    }

    private void CloseOwnedTerminal(Execution execution)
    {
        if (execution.OwnedTerminal == NoTerminal)
        {
            return;
        }

        player.Computer.ClosePrograms(new List<int> { execution.OwnedTerminal });
        execution.OwnedTerminal = NoTerminal;
    }

    private void FinishCapture(Execution execution, bool isFailure)
    {
        CloseOwnedTerminal(execution);
        try
        {
            CaptureMirrorRpc request = execution.Capture;
            using (
                TerminalMirror mirror = new TerminalMirror(
                    checked((int)request.Width),
                    checked((int)request.Height),
                    true
                )
            )
            {
                foreach (OutputEvent item in execution.Output.Events)
                {
                    if (item.Clear)
                    {
                        mirror.ClearScreen();
                    }
                    else
                    {
                        mirror.AddText(item.Text, item.Replace);
                    }
                }

                byte[] png = null;
                List<ulong> timings = new List<ulong>();
                for (int index = 0; index < request.Captures; index++)
                {
                    long start = Stopwatch.GetTimestamp();
                    png = mirror.Capture();
                    long duration = Stopwatch.GetTimestamp() - start;
                    timings.Add((ulong)Math.Max(0L, duration * 1000000L / Stopwatch.Frequency));
                }

                execution.Requester.Reply(
                    new Reply.ExecutionResult(
                        new ExecutionResultReply(
                            execution.Output.ToString(),
                            isFailure,
                            png,
                            timings
                        )
                    )
                );
            }
        }
        catch (Exception error)
        {
            execution.Requester.Fail(error);
        }
    }

    private void Finish(Execution execution, ExecutionResultReply result)
    {
        CloseOwnedTerminal(execution);

        if (execution.PairId == null)
        {
            execution.Requester.Reply(new Reply.ExecutionResult(result));
            return;
        }

        PairExecution pair = pairs[execution.PairId];
        if (execution.First)
        {
            pair.First = result;
        }
        else
        {
            pair.Second = result;
        }

        if (pair.First != null && pair.Second != null)
        {
            pairs.Remove(execution.PairId);
            pair.Requester.Reply(
                new Reply.PairExecutionResult(
                    new PairExecutionResultReply(
                        pair.First.Output,
                        pair.First.IsFailed,
                        pair.Second.Output,
                        pair.Second.IsFailed
                    )
                )
            );
        }
    }

    private string SendQueuedInput(int pid)
    {
        Execution execution = FindExecution(pid);
        if (execution?.Inputs == null || execution.Inputs.Count == 0)
        {
            return null;
        }
        string input = execution.Inputs.Dequeue();
        player.Server.greyScriptHelper.InputUserServerRpc(
            CompressString.StringCompressor.Zip(input),
            pid
        );
        return input;
    }

    private Execution FindExecution(int pid)
    {
        return executions.Values.FirstOrDefault(item => item.Pid == pid);
    }

    private static string CreateId() => Guid.NewGuid().ToString("N");
}
