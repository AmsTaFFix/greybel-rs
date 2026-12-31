using System.Collections.Generic;
using System.Diagnostics;
using System.Threading.Tasks;
using BepInEx;
using GreyHackMessageHook.Game;
using GreyHackMessageHook.Protocol.Provider;
using GreyHackMessageHook.TerminalExtension;
using NetworkMessages;
#if BEPINEX6
using BepInEx.Unity.Mono;
#endif

namespace GreyHackMessageHook
{
    /// <summary>
    /// One run of the deploy script. The script is compiled through the code editor before the terminal opens: a new
    /// terminal's bash loads the computer when it starts, so it finds the program, and no compile overlaps the
    /// terminal's startup. The terminal then runs it, and its hidden prompts and progress lines go to Greybel. Both
    /// windows stay hidden; the installer window shows the progress lines instead.
    /// </summary>
    public sealed class DeploySession
    {
        private const string StopMessage = "The deploy session was stopped";

        private readonly string id;
        private readonly string script;
        private readonly IReadOnlyList<string> arguments;
        private readonly string title;
        private readonly long sequence;
        private readonly PlayerClient client;
        private readonly Stopwatch clock = Stopwatch.StartNew();

        private WindowHandler codeEditorWindow;
        private WindowHandler terminalWindow;
        private volatile bool hasStopRequest;
        private int terminalPid = -1;
        private int inputCount;
        private long inputStart = -1;
        private long inputLength;

        /// <summary>Unity's main thread only.</summary>
        private InstallerWindow installer;

        public DeploySession(
            string id,
            string script,
            IReadOnlyList<string> arguments,
            string title,
            long sequence,
            PlayerClient client
        )
        {
            this.id = id;
            this.script = script;
            this.arguments = arguments;
            this.title = title;
            this.sequence = sequence;
            this.client = client;
        }

        public string GetId()
        {
            return id;
        }

        public long GetSequence()
        {
            return sequence;
        }

        public string GetTitle()
        {
            return title.Length == 0 ? InstallerWindow.Title : title;
        }

        /// <summary>On Unity's main thread.</summary>
        public string DescribeProgress()
        {
            if (installer == null)
            {
                return "Waiting for the previous deploy";
            }
            return installer.GetProgress().Describe();
        }

        public float GetFraction()
        {
            return installer == null ? 0f : installer.GetProgress().GetFraction();
        }

        /// <summary>On Unity's main thread.</summary>
        public void FocusInstaller()
        {
            if (installer != null && installer.IsOpen())
            {
                installer.Focus();
            }
        }

        public async Task Run()
        {
            string errorMessage = "";
            string output = "";
            Task preparation = Task.CompletedTask;
            Logger.Log($"[Deploy {id}] Starting");
            ThreadingHelper.Instance.StartSyncInvoke(OpenInstaller);

            try
            {
                string fileName = TemporaryFileNameGenerator.GenerateRandomString(
                    TemporaryFileNameGenerator.TemporaryFileNameLength
                );
                string commandLine = CreateCommandLine(PosixPath.Join("/", fileName), arguments);
                preparation = Prepare(fileName);
                if (!await FrameWatchdog.Game.Run(preparation))
                {
                    hasStopRequest = true;
                    throw new System.Exception(FrameWatchdog.Game.StallMessage);
                }
                if (hasStopRequest)
                {
                    throw new System.Exception(StopMessage);
                }

                terminalPid = terminalWindow.GetPid();
                DeployRegistry.AddTerminal(terminalPid, this);
                HiddenPromptTable.Register(terminalPid, Relay);

                ScriptExecutionResult result = await terminalWindow.RunScriptInTerminal(
                    commandLine
                );
                output = result.Output;
                if (hasStopRequest)
                {
                    errorMessage = StopMessage;
                }
            }
            catch (System.Exception error)
            {
                errorMessage = error.Message;
                Logger.LogError($"[Deploy {id}] failed: {error}");
            }
            finally
            {
                if (terminalPid >= 0)
                {
                    HiddenPromptTable.Remove(terminalPid);
                    DeployRegistry.RemoveTerminal(terminalPid);
                }
                // After a stall, Prepare may still move /bin/bash back through the code editor.
                await Task.WhenAny(preparation);
                await CloseWindows();
            }

            Logger.Log(
                $"[Deploy {id}] Ended after {clock.ElapsedMilliseconds} ms and {inputCount} inputs"
            );
            ThreadingHelper.Instance.StartSyncInvoke(() => installer?.End(errorMessage));
            Proxy.Publish(new DeployCompletionRpc(id, errorMessage, StringCompressor.Zip(output)));
        }

        /// <summary>Grey Hack splits the line on spaces; arguments cannot be empty or contain spaces.</summary>
        public static string CreateCommandLine(string path, IReadOnlyList<string> arguments)
        {
            var line = new System.Text.StringBuilder(path);
            foreach (string argument in arguments)
            {
                if (argument.Length == 0 || argument.IndexOf(' ') >= 0)
                {
                    throw new System.ArgumentException(
                        $"The deploy script argument \"{argument}\" is empty or contains a space"
                    );
                }
                line.Append(' ').Append(argument);
            }
            return line.ToString();
        }

        public void SendInput(string input)
        {
            if (terminalPid < 0)
            {
                return;
            }
            inputCount++;
            inputLength = input.Length;
            inputStart = clock.ElapsedMilliseconds;
            HiddenPromptTable.SendInput(terminalPid, input);
        }

        public void Stop()
        {
            hasStopRequest = true;
            int pid = terminalPid;
            if (pid >= 0)
            {
                // The server doesn't close a terminal whose script waits in user_input; Terminal.CancelCommand
                // (Ctrl+C) sends this.
                client.SendData(new MessageServer(IdServer.CancelScriptServerRpc, pid));
            }
            // The code editor stays open: Prepare moves /bin/bash back through it, and Run closes it after that.
            terminalWindow?.Close();
        }

        /// <summary>On the network reader thread; routes progress to Greybel and other output to the game.</summary>
        internal bool ProcessPrint(PrintSentClientRpc print, PlayerClient playerClient)
        {
            string text = StringCompressor.Unzip(print.ZipOutput);
            if (text.IndexOf(CommandBatch.Prefix, System.StringComparison.Ordinal) < 0)
            {
                return false;
            }

            var progressLines = new List<string>();
            string visibleText = DeployPrint.Split(text, progressLines);
            var steps = new List<Deploy.Progress>();
            foreach (string line in progressLines)
            {
                Proxy.Publish(new DeployProgressRpc(id, StringCompressor.Zip(line)));
                steps.AddRange(DeployPrint.ReadProgress(line));
            }
            if (steps.Count > 0)
            {
                ThreadingHelper.Instance.StartSyncInvoke(() =>
                {
                    foreach (Deploy.Progress step in steps)
                    {
                        installer?.Apply(step);
                    }
                });
            }

            if (visibleText == null)
            {
                return true;
            }

            byte[] zipOutput = StringCompressor.Zip(visibleText);
            Proxy.Deliver(new PrintSentClientRpc(zipOutput, print.ReplaceText, print.WindowPid));
            ThreadingHelper.Instance.StartSyncInvoke(() =>
                GamePrint.Show(playerClient, zipOutput, print.ReplaceText, print.WindowPid)
            );
            return true;
        }

        /// <summary>On the network reader thread.</summary>
        private void Relay(string line)
        {
            if (inputStart >= 0)
            {
                Logger.Log(
                    $"[Deploy {id}] Input {inputCount} ({inputLength} characters) took {clock.ElapsedMilliseconds - inputStart} ms"
                );
            }
            Proxy.Publish(new DeployPromptRpc(id, StringCompressor.Zip(line)));
        }

        /// <summary>
        /// Opens the code editor, compiles the script at <c>/<paramref name="fileName"/></c> through it, then opens the
        /// terminal with a custom /bin/bash moved away: Grey Hack's terminal runs a script at /bin/bash instead of its
        /// own shell. The script deletes its program when it starts. After a stop request, it ends before moving
        /// /bin/bash.
        /// </summary>
        private async Task Prepare(string fileName)
        {
            float potentialUsedRam =
                Computer.GetRamUsage("CodeEditor") + Computer.GetRamUsage("Terminal");

            Logger.Log($"[Deploy {id}] Current RAM used: {RamUsage.TotalRamUsage} MB");

            if (!RamUsage.HasEnoughRam(potentialUsedRam))
            {
                throw new System.Exception("Not enough RAM to start the deploy script");
            }

            codeEditorWindow = await WindowHandler.OpenWindow(
                client,
                "CodeEditor.exe",
                isHidden: true
            );

            long compileStart = clock.ElapsedMilliseconds;
            string path = PosixPath.Join("/", fileName);
            await codeEditorWindow.BuildScript(
                $"get_shell.host_computer.File(\"{path}\").delete;{script}",
                fileName
            );
            Logger.Log(
                $"[Deploy {id}] Compiled the deploy script in {clock.ElapsedMilliseconds - compileStart} ms"
            );

            FileSystem.Carpeta folder = await codeEditorWindow.GetFolder(BashMove.Folder);
            bool hasBash = folder.files.Exists(f => f.GetNombre() == BashMove.Name);

            if (hasStopRequest)
            {
                throw new System.Exception(StopMessage);
            }

            System.Func<Task<WindowHandler>> openTerminal = () =>
                WindowHandler.OpenWindow(client, "Terminal.exe", isHidden: true);

            if (hasBash)
            {
                var move = new BashMove(
                    codeEditorWindow.MoveFile,
                    failure => Logger.LogError($"[Deploy {id}] {failure}")
                );
                terminalWindow = await move.Run(
                    TemporaryFileNameGenerator.GenerateRandomString(
                        TemporaryFileNameGenerator.TemporaryFileNameLength
                    ),
                    openTerminal
                );
            }
            else
            {
                terminalWindow = await openTerminal();
            }

            Logger.Log($"[Deploy {id}] Opened the windows after {clock.ElapsedMilliseconds} ms");
        }

        private void OpenInstaller()
        {
            try
            {
                installer = new InstallerWindow(id, title, Stop);
            }
            catch (System.Exception error)
            {
                Logger.LogError($"[Deploy {id}] the installer window failed: {error}");
            }
        }

        private async Task CloseWindows()
        {
            try
            {
                if (codeEditorWindow != null)
                {
                    await codeEditorWindow.Dispose();
                    codeEditorWindow = null;
                }

                if (terminalWindow != null)
                {
                    await terminalWindow.Dispose();
                    terminalWindow = null;
                }
            }
            catch (System.Exception error)
            {
                Logger.LogError($"[Deploy {id}] closing the windows failed: {error}");
            }
        }
    }
}
