using System;
using System.Collections.Concurrent;
using System.Collections.Generic;
using System.Linq;
using System.Threading;
using BepInEx;
using CompressString;
using GreyHackMessageHook.Greybel;
using GreyHackMessageHook.Payloads;
using GreyHackMessageHook.Protocol.Provider;
using Miniscript;
#if BEPINEX6
using BepInEx.Unity.Mono;
#endif

namespace GreyHackMessageHook
{
    public static class ContextRegistry
    {
        public const string RootUser = "root";
        private const string RootHome = "/root";
        private const string UserHome = "/home/";

        public class ContextProcess
        {
            private static readonly System.TimeSpan Compilation = System.TimeSpan.FromSeconds(10);

            private readonly ConcurrentQueue<Action> requests = new ConcurrentQueue<Action>();

            /// <summary>The program VM may only be touched by the program thread during execution.</summary>
            public void Post(Action request)
            {
                requests.Enqueue(request);
            }

            public void RunRequests()
            {
                while (requests.TryDequeue(out Action request))
                {
                    try
                    {
                        request();
                    }
                    catch (Exception error)
                    {
                        Logger.LogError("Debugger request failed: " + error);
                    }
                }
            }

            public int Pid = -1;
            public FilePath FilePath;
            public string BasePath;

            public string Source;

            public SourceMap SourceMap;

            /// <summary>
            /// In strict GreyScript the game treats <c>debugger</c> as an identifier, not a breakpoint.
            /// </summary>
            public bool StrictMode;
            public List<string> Params;
            public string ProgramName;
            public Computer Computer;
            public string ContextId;
            public bool DebugMode;
            public readonly CallProfiler Profiler;
            public List<Breakpoint> Breakpoints;
            public GreyInterpreter.HelperConfigInterpreter HelperConfigInterpreter;
            public AppController AppController;

            public ContextTerminal Terminal;
            public HelperScript HelperScript;
            public PlayerServer Player;
            public string ActiveUser;

            /// <summary>The game terminal prints only the error (<c>Interpreter.ReportError</c>).</summary>
            public bool PrintsCallStack;

            /// <summary>The safe-mode terminal's <c>launch</c> doesn't need the file's execute permission.</summary>
            public bool SafeTerminal;

            /// <summary>Terminal images drawn from the program's first output; width and height 0 draw none.</summary>
            public (int Width, int Height, bool Frames) Capture;

            /// <summary>False makes the program's terminal vanilla, as Greybel's <c>features: []</c> does.</summary>
            public bool HasTerminalExtension = true;

            /// <summary>The source line of the last pause, for the run monitor.</summary>
            public volatile int PauseLine;

            private readonly System.Diagnostics.Stopwatch clock =
                new System.Diagnostics.Stopwatch();
            private TimeSpan coverTimeAtStart;
            private volatile bool hasEnded;

            private int endClaim;

            public TimeSpan CoverTime { get; private set; }
            private volatile bool hasFailure;

            public TimeSpan GetDuration()
            {
                return clock.Elapsed;
            }

            public RunPhase GetPhase()
            {
                if (hasEnded)
                {
                    return hasFailure ? RunPhase.Failure : RunPhase.End;
                }
                Greybel.Interpreter interpreter = AppController?.AppInstance?.Interpreter;
                if (interpreter?.vm != null && interpreter.vm.pause)
                {
                    return RunPhase.Pause;
                }
                if (interpreter != null && interpreter.HasInputWait())
                {
                    return RunPhase.InputWait;
                }
                return RunPhase.Run;
            }

            private void StartCapture()
            {
                if (Capture.Width <= 0 || Capture.Height <= 0)
                {
                    return;
                }
                ContextTerminal terminal = Terminal;
                if (!ThreadingHelper.Instance.InvokeRequired)
                {
                    terminal.ConfigureFrames(Capture.Width, Capture.Height, Capture.Frames);
                    return;
                }
                using ManualResetEventSlim captureReady = new ManualResetEventSlim(false);
                ThreadingHelper.Instance.StartSyncInvoke(() =>
                {
                    try
                    {
                        terminal.ConfigureFrames(Capture.Width, Capture.Height, Capture.Frames);
                    }
                    catch (Exception error)
                    {
                        UnityEngine.Debug.LogWarning("Terminal capture failed: " + error.Message);
                    }
                    finally
                    {
                        captureReady.Set();
                    }
                });
                captureReady.Wait(Compilation);
            }

            public ContextProcess(
                string contextId,
                bool debugMode,
                PlayerServer player,
                string basePath,
                string filePath,
                string programName,
                string source,
                SourceMap sourceMap,
                bool strictMode,
                List<string> parameters,
                Computer computer,
                List<Breakpoint> breakpoints,
                string activeUser = RootUser,
                bool printsCallStack = true,
                bool safeTerminal = false,
                bool profile = false,
                bool profileLines = false
            )
            {
                this.Profiler = profile ? new CallProfiler(profileLines) : null;
                this.PrintsCallStack = printsCallStack;
                this.SafeTerminal = safeTerminal;
                this.SourceMap = sourceMap;
                this.StrictMode = strictMode;
                this.Params = parameters;
                this.ContextId = contextId;
                this.DebugMode = debugMode;
                this.Player = player;
                this.FilePath = new FilePath(filePath);
                this.BasePath = basePath;
                this.ProgramName = programName;
                this.Breakpoints = breakpoints;
                this.Source = source;
                this.Computer = computer;
                this.ActiveUser = activeUser;
            }

            public void Start()
            {
                if (Pid != -1)
                {
                    return;
                }

                string home = Home;
                clock.Start();
                coverTimeAtStart = GreyHackMessageHook.CoverTime.Game.Measure();
                Pid = Computer.AddProcess(
                    ProgramName,
                    ActiveUser,
                    0,
                    isScript: true,
                    isTerminal: false,
                    Computer.GetID(),
                    -1,
                    true
                );
                HelperConfigInterpreter = new GreyInterpreter.HelperConfigInterpreter(
                    Pid,
                    ActiveUser,
                    home,
                    $"{home}/{ProgramName}",
                    $"{home}/{ProgramName}",
                    Computer.GetPublicIP(),
                    0,
                    null,
                    false,
                    SafeTerminal,
                    Pid
                );
                Terminal = new ContextTerminal(Pid, ContextId, home, ActiveUser);
                StartCapture();
                AppController = new AppController(
                    this,
                    Player,
                    FilePath,
                    Source,
                    Pid,
                    Computer,
                    HelperConfigInterpreter
                );
                HelperScript = new HelperScript(Pid);
                HelperScript.SetAppLauncher(AppController);

                Player.greyScriptHelper.helperScript.TryAdd(Pid, HelperScript);
            }

            private string Home => ActiveUser == RootUser ? RootHome : $"{UserHome}{ActiveUser}";

            public string BinaryPath => $"{Home}/{ProgramName}";

            private bool hasProgramBinary;

            public void WriteBinary(GreyInterpreter interpreter)
            {
                FileSystem.Fichero current = Computer
                    .GetFileSystem()
                    .GetFichero(BinaryPath, includeSymLinks: false);

                if (current != null)
                {
                    if (
                        !(current is FileSystem.Archivo file)
                        || !file.IsBinario()
                        || !file.IsTypeFile(FileSystem.Fichero.TypeFile.Script)
                    )
                    {
                        Logger.LogError(
                            "WriteBinary - "
                                + BinaryPath
                                + " isn't a binary: the program can't launch itself"
                        );
                        return;
                    }

                    RemoveBinary();
                }

                string error = PlayerUtils.CrearArchivoSyncClients(
                    Home,
                    ProgramName,
                    Source,
                    ProgramName,
                    "",
                    ActiveUser,
                    isBinario: true,
                    isLibrary: false,
                    isScript: true,
                    isLog: false,
                    Computer,
                    interpreter
                );

                if (!string.IsNullOrEmpty(error))
                {
                    Logger.LogError("WriteBinary - " + error);
                    return;
                }

                hasProgramBinary = true;
                ProgramBinaryTable.Register(Source, new ProgramBinary(SourceMap, StrictMode));
            }

            /// <summary>
            /// Avoids the script-deletion log, and reads the computer again: saving the copy the program began with
            /// would undo the program's changes.
            /// </summary>
            private void RemoveBinary()
            {
                FileSystem.Fichero initial = Computer
                    .GetFileSystem()
                    .GetFichero(BinaryPath, includeSymLinks: false);
                FileSystem.Carpeta initialParent = initial?.GetParent();
                if (initialParent != null)
                {
                    Computer.GetFileSystem().RemoveFichero(initial, initialParent.GetRuta());
                }

                Computer current = ServerMap.Singleton.GetRemoteComputer(Computer.GetID());
                if (current == null)
                {
                    return;
                }

                FileSystem.Fichero binary = current
                    .GetFileSystem()
                    .GetFichero(BinaryPath, includeSymLinks: false);
                FileSystem.Carpeta parent = binary?.GetParent();

                if (
                    parent != null
                    && current.GetFileSystem().RemoveFichero(binary, parent.GetRuta())
                )
                {
                    Database.Singleton.SyncFileSystemDB(current, onlyFileSystem: true);
                }
            }

            /// Sends the error with its original location: the parser maps compiled lines through the source map.
            public void ReportError(MiniscriptException error)
            {
                string description = error.Description();
                string location = error.location?.ToString();
                string message =
                    location != null && description.EndsWith(" " + location)
                        ? description.Substring(0, description.Length - location.Length - 1)
                        : description;

                PlayerServerEx.SendData(
                    new ContextErrorRpc(
                        ContextId,
                        message,
                        error.location?.context ?? "",
                        error.location?.lineNum ?? 0
                    ),
                    Player
                );
            }

            /// <summary>Allows only one of completion and disposal to release the context.</summary>
            private bool TryClaimEnd()
            {
                return Interlocked.CompareExchange(ref endClaim, 1, 0) == 0;
            }

            public void Finish(bool isFailure)
            {
                if (Pid == -1 || !TryClaimEnd())
                {
                    return;
                }
                hasFailure = isFailure;

                string contextId = ContextId;
                PlayerServer player = Player;
                if (Profiler != null)
                {
                    PlayerServerEx.SendData(
                        new ContextProfileRpc(
                            contextId,
                            Game.StringCompressor.Zip(
                                ContextPayloadTable.ProfileEntries.Write(Profiler.GetProfile())
                            ),
                            Profiler.Lines == null
                                ? null
                                : Game.StringCompressor.Zip(
                                    ContextPayloadTable.LineProfileEntries.Write(
                                        Profiler.Lines.GetProfile()
                                    )
                                )
                        ),
                        player
                    );
                }
                if (Terminal.HasCapture())
                {
                    using ManualResetEventSlim captureReady = new ManualResetEventSlim(false);
                    ThreadingHelper.Instance.StartSyncInvoke(() =>
                    {
                        try
                        {
                            Terminal.PublishFinalImage();
                        }
                        finally
                        {
                            captureReady.Set();
                        }
                    });
                    captureReady.Wait(Compilation);
                }
                Release();
                contextRegistry.TryRemove(contextId, out _);
                PlayerServerEx.SendData(
                    new ContextCompletionRpc(contextId, isFailure, ToMicroseconds(CoverTime)),
                    player
                );
            }

            public void Dispose()
            {
                if (TryClaimEnd())
                {
                    Release();
                }
            }

            private void Release()
            {
                if (Pid == -1)
                {
                    return;
                }
                clock.Stop();
                CoverTime = GreyHackMessageHook.CoverTime.Game.Measure() - coverTimeAtStart;
                hasEnded = true;

                ContextTerminal terminal = Terminal;

                ThreadingHelper.Instance.StartSyncInvoke(() =>
                {
                    terminal.Cancel();
                    terminal.Dispose();
                });

                Greybel.Interpreter interpreter = AppController.AppInstance.WaitForCompilation(
                    Compilation
                );
                if (interpreter != null)
                {
                    // Computer.SyncProcesos saves the complete computer; the copy the program began with would undo its
                    // later changes.
                    Computer current =
                        ServerMap.Singleton.GetRemoteComputer(Computer.GetID()) ?? Computer;
                    current.CloseProgram(Pid, interpreter, true);
                }
                AppController.KillScript(isTerminal: true);
                HelperScript.FinishMining();
                Player.greyScriptHelper.helperScript.TryRemove(Pid, out var _);
                if (interpreter != null)
                {
                    RuntimeMetadataRegistry.Dispose(interpreter);
                }
                if (hasProgramBinary)
                {
                    ProgramBinaryTable.Unregister(Source);
                    RemoveBinary();
                    hasProgramBinary = false;
                }
                Pid = -1;
            }
        }

        private static readonly ConcurrentDictionary<string, ContextProcess> contextRegistry =
            new ConcurrentDictionary<string, ContextProcess>();

        public static string CreateContext(
            string id,
            bool debugMode,
            PlayerServer player,
            string basePath,
            string filePath,
            string programName,
            string source,
            SourceMap sourceMap,
            bool strictMode,
            List<string> parameters,
            Computer computer,
            List<Breakpoint> breakpoints,
            string activeUser = RootUser,
            bool printsCallStack = true,
            bool safeTerminal = false,
            bool profile = false,
            bool profileLines = false,
            (int Width, int Height, bool Frames) capture = default,
            bool hasTerminalExtension = true
        )
        {
            ServerAccess.Require();

            ContextProcess process = new ContextProcess(
                id,
                debugMode,
                player,
                basePath,
                filePath,
                programName,
                source,
                sourceMap,
                strictMode,
                parameters,
                computer,
                breakpoints,
                activeUser,
                printsCallStack,
                safeTerminal,
                profile,
                profileLines
            )
            {
                Capture = capture,
                HasTerminalExtension = hasTerminalExtension,
            };

            // AppInstance.Start may precede the process.Start return, so register its terminal first.
            Add(process);
            process.Start();

            return id;
        }

        public static void Add(ContextProcess process)
        {
            if (!contextRegistry.TryAdd(process.ContextId, process))
            {
                throw new InvalidOperationException($"Context already exists: {process.ContextId}");
            }
        }

        public static void CaptureTerminal(CaptureTerminalRpc request)
        {
            RespondTerminalImage(
                request.ContextId,
                terminal => terminal.Capture(request.Width, request.Height)
            );
        }

        public static void ConfigureTerminalFrames(TerminalFrameConfigRpc request)
        {
            RespondTerminalImage(
                request.ContextId,
                terminal =>
                    terminal.ConfigureFrames(request.Width, request.Height, request.IsEnabled)
            );
        }

        public static void HandleTerminalMessage(Typeport.Duplex.Message message)
        {
            int pid;
            Action<ContextTerminal> action;
            switch (message)
            {
                case PrintSentClientRpc print:
                    pid = print.WindowPid;
                    if (TerminalExtension.TerminalExtensionHost.HasSession(pid))
                    {
                        action = terminal => terminal.ReceivePrint();
                        break;
                    }
                    string text = TerminalExtension.TerminalPrint.Read(print).Text;
                    bool replace = print.ReplaceText;
                    action = terminal => terminal.AddOutput(text, replace);
                    break;
                case ClearScreenClientRpc clear:
                    pid = clear.TerminalPid;
                    action = terminal => terminal.ClearOutput();
                    break;
                default:
                    return;
            }

            ContextTerminal terminal = GetContextByPid(pid)?.Terminal;
            if (terminal != null)
            {
                ThreadingHelper.Instance.StartSyncInvoke(() => action(terminal));
            }
        }

        private static void RespondTerminalImage(
            string contextId,
            Func<ContextTerminal, byte[]> capture
        )
        {
            ThreadingHelper.Instance.StartSyncInvoke(() =>
            {
                ContextTerminal terminal = GetContext(contextId)?.Terminal;
                if (terminal == null)
                {
                    Proxy.Publish(
                        new TerminalImageRpc(
                            contextId,
                            0,
                            new byte[0],
                            "The program context is unavailable"
                        )
                    );
                    return;
                }

                try
                {
                    byte[] png = capture(terminal);
                    Proxy.Publish(
                        new TerminalImageRpc(contextId, terminal.GetTimeMicroseconds(), png, "")
                    );
                }
                catch (Exception error)
                {
                    Proxy.Publish(new TerminalImageRpc(contextId, 0, new byte[0], error.Message));
                }
            });
        }

        public static ContextProcess GetContext(string id)
        {
            ContextProcess process = null;
            contextRegistry.TryGetValue(id, out process);
            return process;
        }

        public static ContextProcess GetContextByPid(int pid)
        {
            ContextProcess process = contextRegistry.Values.FirstOrDefault(process =>
                process.Pid == pid
            );

            return process;
        }

        /// <summary>Stops a context and reports its disposal, including after concurrent completion; false for an unknown context.</summary>
        public static bool Stop(string id)
        {
            ContextProcess process = GetContext(id);
            if (process == null)
            {
                return false;
            }
            DisposeContext(id);
            PlayerServerEx.SendData(
                new ContextDisposalRpc(id, ToMicroseconds(process.CoverTime)),
                process.Player
            );
            return true;
        }

        private static long ToMicroseconds(TimeSpan time)
        {
            return time.Ticks / (TimeSpan.TicksPerMillisecond / 1000);
        }

        public static int GetCount()
        {
            int count = 0;
            foreach (KeyValuePair<string, ContextProcess> item in contextRegistry)
            {
                if (item.Value.Pid != -1)
                {
                    count++;
                }
            }
            return count;
        }

        public static List<ContextProcess> GetContexts()
        {
            return contextRegistry.Values.Where(process => process.Pid != -1).ToList();
        }

        public static bool DisposeContext(string id)
        {
            ContextProcess process = null;
            contextRegistry.TryGetValue(id, out process);

            if (process == null)
            {
                return false;
            }

            process.Dispose();

            return contextRegistry.TryRemove(id, out _);
        }
    }
}
