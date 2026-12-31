using System.Diagnostics;
using System.Globalization;
using System.Threading;
using CPULimiter;
using Miniscript;
using NetworkMessages;
using static GreyInterpreter;

namespace GreyHackMessageHook.Greybel
{
    public class AppInstance
    {
        private Thread scriptThread;

        private readonly ManualResetEventSlim compilation = new ManualResetEventSlim(false);

        public Interpreter Interpreter;

        private static readonly System.TimeSpan ListenTime = System.TimeSpan.FromSeconds(5);

        public Interpreter WaitForCompilation(System.TimeSpan timeout)
        {
            compilation.Wait(timeout);
            return Interpreter;
        }

        public void Start(
            AppLauncher launcher,
            ContextRegistry.ContextProcess process,
            FilePath filePath,
            string source,
            string playerId,
            string computerId,
            string playerComputerId,
            CustomVector.Vector2 posNodoPlayer,
            HelperConfigInterpreter helperConfigInterpreter,
            string serialCpuSockets,
            System.Action<Interpreter> notifyInterpreter
        )
        {
            Thread.CurrentThread.CurrentCulture = CultureInfo.InvariantCulture;
            HostInfo.name = "Greyscript";
            string sourceBash = XmlGlobal.CacheText.configGeneration["bash"];
            string defaultBashId = Computer.Md5Sum(sourceBash);
            scriptThread = new Thread(
                (ThreadStart)
                    delegate
                    {
                        try
                        {
                            Run(
                                launcher,
                                process,
                                filePath,
                                source,
                                playerId,
                                computerId,
                                playerComputerId,
                                posNodoPlayer,
                                helperConfigInterpreter,
                                serialCpuSockets,
                                defaultBashId,
                                notifyInterpreter
                            );
                        }
                        finally
                        {
                            compilation.Set();
                        }
                    }
            );
            scriptThread.Start();
        }

        private void Run(
            AppLauncher launcher,
            ContextRegistry.ContextProcess process,
            FilePath filePath,
            string source,
            string playerId,
            string computerId,
            string playerComputerId,
            CustomVector.Vector2 posNodoPlayer,
            HelperConfigInterpreter helperConfigInterpreter,
            string serialCpuSockets,
            string defaultBashId,
            System.Action<Interpreter> notifyInterpreter
        )
        {
            Interpreter = new Interpreter(
                process.ContextId,
                process.DebugMode,
                filePath,
                source,
                playerId,
                computerId,
                playerComputerId,
                posNodoPlayer,
                helperConfigInterpreter,
                serialCpuSockets,
                defaultBashId
            );
            Interpreter.Params = process.Params;
            Interpreter.PrintsCallStack = process.PrintsCallStack;
            notifyInterpreter(Interpreter);
            Interpreter.hostData.SetAppLauncher(launcher);
            // MainClass.Main assigns the player's pending shell to a program running off the player computer.
            if (computerId != playerComputerId)
            {
                Computer hostComputer = ServerMap.Singleton.GetRemoteComputer(computerId);
                string publicIp = hostComputer.GetPublicIP();
                Shell shell = new Shell(
                    hostComputer.GetID(),
                    Interpreter.activeUser,
                    publicIp,
                    publicIp,
                    hostComputer.GetLocalIP(),
                    hostComputer.GetNombreMaquina(),
                    Interpreter.startNumBounces,
                    Interpreter.prevConnIp
                );
                Interpreter.hostData.AddPendingShell(shell);
            }
            Stopwatch stopwatch = new Stopwatch();
            bool isPauseActive = false;
            CpuUsage cpuUsage = new CpuUsage();
            do
            {
                Interpreter.RunUntilDone(0.01, returnEarly: true);
                RuntimeMetadata metadata = RuntimeMetadataRegistry.GetMetadata(Interpreter);
                if (
                    metadata?.pendingEvaluation != null
                    && Interpreter.vm.GetTopContext() == metadata.pendingEvaluation.context
                )
                {
                    Interpreter.vm.pause = true;
                    metadata.FinishEvaluation(process.AppController.Player);
                }
                compilation.Set();
                process?.RunRequests();
                Thread.Yield();
                Interpreter.SendPendingPrint();
                Interpreter.SendPendingSniffers();
                Interpreter.ShouldSendFolders(stopwatch);
                if (Interpreter.Paused() && !isPauseActive && !Interpreter.hostData.canceled)
                {
                    isPauseActive = true;
                }
                if (isPauseActive && Interpreter.hostData.canceled)
                {
                    isPauseActive = false;
                    Interpreter.Resume();
                }
                if (!Interpreter.Running() && Interpreter.hostData.IsPendingVM())
                {
                    string childComputerId = Interpreter.computerID;
                    HelperScript.HelperVmState lastVm = Interpreter.hostData.GetLastVM();
                    if (Interpreter.exitBashReboot)
                    {
                        // MainClass: rebooting the terminal's computer also exits the program that started the
                        // terminal.
                        lastVm = Interpreter.hostData.GetLastVM();
                    }
                    int bouncesBeforeExit = Interpreter.GetStartNumBounces();
                    if (lastVm != null)
                    {
                        Interpreter.SetVmState(lastVm);
                        // MainClass closes a launched program's window on return, but not its launcher's window.
                        CloseWindowAbove(Interpreter.hostData.GetContStack());
                    }
                    // MainClass: ending a terminal's bash (exit, interrupt, reboot) closes the remote's programs
                    // (`flag4`).
                    bool endedTerminal =
                        Interpreter.exitingBash
                        || Interpreter.interruptConnection
                        || Interpreter.exitBashReboot;
                    if (endedTerminal)
                    {
                        // MainClass.UpdateTerminalClient removes the terminal's shell from the pending shells.
                        Interpreter.hostData.RemoveLastShell();
                    }
                    Interpreter.exitingBash = false;
                    Interpreter.exitBashReboot = false;
                    Interpreter.interruptConnection = false;
                    // MainClass: a crashed launched program resets the custom object; the launcher continues with
                    // non-crash state.
                    if (Interpreter.hostData.scriptCrash)
                    {
                        Interpreter.hostData.ResetCustomObject();
                        Interpreter.hostData.scriptCrash = false;
                    }
                    // Match MainClass by terminating the launched program's process with the program.
                    if (Interpreter.hostData.subPID > 0)
                    {
                        using (new FilesystemLock(childComputerId, Interpreter.GetScriptID()))
                        {
                            Computer remoteComputer = Interpreter.hostData.GetRemoteComputer(
                                childComputerId,
                                partialObj: false,
                                checkConnection: false
                            );
                            if (remoteComputer != null)
                            {
                                remoteComputer.CloseProgram(
                                    Interpreter.hostData.subPID,
                                    Interpreter,
                                    scriptFinished: true
                                );
                                if (endedTerminal)
                                {
                                    Interpreter.hostData.CloseRemotePrograms(
                                        remoteComputer,
                                        bouncesBeforeExit
                                    );
                                }
                            }
                            Interpreter.hostData.subPID = 0;
                        }
                    }
                    else if (endedTerminal)
                    {
                        using (new FilesystemLock(childComputerId, Interpreter.GetScriptID()))
                        {
                            Computer remoteComputer = Interpreter.hostData.GetRemoteComputer(
                                childComputerId,
                                partialObj: false,
                                checkConnection: false
                            );
                            if (remoteComputer != null)
                            {
                                Interpreter.hostData.CloseRemotePrograms(
                                    remoteComputer,
                                    bouncesBeforeExit
                                );
                            }
                        }
                    }
                }
            } while (Interpreter.Running() || IsStoppedAtEnd(process));

            process?.RunRequests();
            RuntimeMetadataRegistry
                .GetMetadata(Interpreter)
                ?.CancelEvaluation(process?.AppController.Player);

            // MainClass closes the window on a crash (CloseWindowAbove(-1)) and when the program returns to bash. A
            // context runs the program at depth 0 with no bash to return to, so the window closes whenever it ends.
            CloseWindowAbove(-1);
            Interpreter.SendPendingPrint();
            Interpreter
                .GetHostComputer(checkConnection: false)
                ?.CloseProgram(Interpreter.hostData.PID, Interpreter, scriptFinished: true);

            MessageProcess messageProcess = new MessageProcess(
                IdProcess.ScriptEnd,
                Interpreter.hostData
            );
            Interpreter.SendMessage(messageProcess);
            // End the context only after the client receives the program's final print.
            (launcher as AppController)?.MessagesEnd.Wait(ListenTime);
            process?.Finish(Interpreter.hostData.scriptCrash);
        }

        private void CloseWindowAbove(int depth)
        {
            object gui = RelevantGameMemberTable.InterpreterGui?.GetValue(Interpreter);
            if (gui != null)
            {
                RelevantGameMemberTable.GuiStateCloseWindowAbove?.Invoke(
                    gui,
                    new object[] { depth }
                );
            }
        }

        /// <summary>At a final <c>debugger</c>, no code remains, but evaluation continues until resume or exit.</summary>
        private bool IsStoppedAtEnd(ContextRegistry.ContextProcess process)
        {
            RuntimeMetadata metadata = RuntimeMetadataRegistry.GetMetadata(Interpreter);

            return process != null
                && metadata != null
                && metadata.activeBreakpoint
                && !Interpreter.hostData.canceled
                && process.GetPhase() == RunPhase.Pause;
        }
    }
}
