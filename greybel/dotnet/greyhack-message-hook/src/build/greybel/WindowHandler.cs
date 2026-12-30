using System.Collections.Generic;
using System.Threading.Tasks;
using BepInEx;
using GreyHackMessageHook.Game;
using GreyHackMessageHook.Protocol.Provider;
using HarmonyLib;
using NetworkMessages;
using Newtonsoft.Json;
using ProgramVisual;
using Typeport.Duplex;
using Message = Typeport.Duplex.Message;
#if BEPINEX6
using BepInEx.Unity.Mono;
#endif

namespace GreyHackMessageHook
{
    [HarmonyPatch(typeof(ProgramWindow))]
    public static class ProgramWindowProcesarPatch
    {
        [HarmonyPostfix]
        [HarmonyPatch("Procesar")]
        static void ProcesarPostfix(ProgramWindow __instance)
        {
            Ventana window = (Ventana)
                RelevantGameMemberTable.ProgramWindowVentana.GetValue(__instance);
            WindowHandler.EmitNewWindow(window);
        }
    }

    public delegate void NewWindowEventHandler(Ventana window);

    public class WindowHandler
    {
        private const int RequestTimeoutMs = 10000;
        public static event NewWindowEventHandler NotifyNewWindow;

        public static void EmitNewWindow(Ventana window)
        {
            NotifyNewWindow?.Invoke(window);
        }

        public static void AddNewWindowListener(NewWindowEventHandler handler)
        {
            NotifyNewWindow += handler;
        }

        public static void RemoveNewWindowListener(NewWindowEventHandler handler)
        {
            NotifyNewWindow -= handler;
        }

        private static bool IsDeliveredTo(Message message, int pid)
        {
            return Proxy.Converter.GetWindowPids(message).Contains(pid);
        }

        private PlayerClient client;
        private Ventana window;
        private readonly PromptSignal prompt = new PromptSignal();
        private string outputBuffer = "";
        private bool isDisposeComplete = false;
        private bool isCloseComplete = false;

        /// <param name="isHidden">
        /// Hide before Grey Hack displays the window or adds it to the taskbar.
        /// </param>
        public static Task<WindowHandler> OpenWindow(
            PlayerClient client,
            string command,
            string user = ContextRegistry.RootUser,
            bool isHidden = false
        )
        {
            return Task.Run(async () =>
            {
                System.Action<Ventana> hide = isHidden
                    ? HiddenWindowTable.Hide
                    : (System.Action<Ventana>)null;
                using (var launch = new WindowLaunch(InternalBash.Singleton.GetPID(), hide))
                {
                    Ventana window = await launch.Run(
                        () =>
                        {
                            FileSystem.Carpeta folder = client
                                .player.pc.GetFileSystem()
                                .GetCarpetaUser(user);
                            string remoteNetId = client.player.pc.GetID();
                            InternalBash.Singleton.ProcesaLinea(command, remoteNetId, folder, user);
                        },
                        RequestTimeoutMs
                    );

                    var handler = new WindowHandler(client, window);
                    if (launch.HasPrompt(window.GetPID()))
                    {
                        handler.prompt.Show();
                    }
                    return handler;
                }
            });
        }

        public WindowHandler(PlayerClient client, Ventana window)
        {
            this.client = client;
            this.window = window;

            InitializeListeners();
        }

        private void InitializeListeners()
        {
            Proxy.RegisterMessageListener(ReceiveMessage);
        }

        private void ReceiveMessage(Message candidate)
        {
            if (!IsDeliveredTo(candidate, window.GetPID()))
                return;
            switch (candidate)
            {
                case InputSentClientRpc _:
                {
                    Logger.Log("InputSentClientRpc received, marking input as ready");
                    prompt.Show();
                    break;
                }
                case PrintSentClientRpc printMessage:
                {
                    Logger.Log("PrintSentClientRpc received, appending output");
                    outputBuffer += StringCompressor.Unzip(printMessage.ZipOutput);
                    break;
                }
                case CloseProgramClientRpc _:
                {
                    Logger.Log("CloseProgramClientRpc received, marking as disposed");
                    isCloseComplete = true;
                    prompt.Close();

                    if (!isDisposeComplete)
                    {
                        _ = Dispose();
                    }

                    break;
                }
            }
        }

        public int GetPid()
        {
            return window.GetPID();
        }

        public Task<FileSystem.Carpeta> GetFolder(string path)
        {
            if (isDisposeComplete)
                return Task.FromException<FileSystem.Carpeta>(
                    new System.Exception("WindowHandler is disposed")
                );
            if (isCloseComplete)
                return Task.FromException<FileSystem.Carpeta>(
                    new System.Exception("WindowHandler is closed")
                );

            TaskCompletionSource<FileSystem.Carpeta> tcs =
                new TaskCompletionSource<FileSystem.Carpeta>();

            ThreadingHelper.Instance.StartSyncInvoke(async () =>
            {
                try
                {
                    FolderContentsServerRpc request = new FolderContentsServerRpc(
                        path,
                        window.GetActiveUser(),
                        window.GetPID()
                    );
                    Message candidate = await Proxy.Request(
                        () =>
                            client.SendData(
                                Proxy.Converter.Encode(request).ToGameMessage<MessageServer>()
                            ),
                        (candidate) =>
                        {
                            return (
                                    candidate is CloseConnectionClientRpc
                                    || candidate is UpdateWindowClientRpc
                                ) && IsDeliveredTo(candidate, window.GetPID());
                        },
                        RequestTimeoutMs
                    );

                    if (candidate == null)
                    {
                        throw new System.Exception("Timeout waiting for folder contents candidate");
                    }

                    if (candidate is CloseConnectionClientRpc closeConnection)
                    {
                        throw new System.Exception(
                            "Failed to get folder content: " + closeConnection.Message
                        );
                    }

                    UpdateWindowClientRpc updateWindow = (UpdateWindowClientRpc)candidate;
                    FileSystem.Carpeta folder = JsonConvert.DeserializeObject<FileSystem.Carpeta>(
                        StringCompressor.Unzip(updateWindow.ZipFolder)
                    );

                    tcs.SetResult(folder);
                }
                catch (System.Exception e)
                {
                    tcs.SetException(e);
                }
            });

            return tcs.Task;
        }

        public Task<bool> MoveFile(
            string sourcePath,
            string destinationDirectory,
            string destinationFileName
        )
        {
            if (isDisposeComplete)
                return Task.FromException<bool>(new System.Exception("WindowHandler is disposed"));
            if (isCloseComplete)
                return Task.FromException<bool>(new System.Exception("WindowHandler is closed"));

            TaskCompletionSource<bool> tcs = new TaskCompletionSource<bool>();

            ThreadingHelper.Instance.StartSyncInvoke(async () =>
            {
                try
                {
                    CheckMoveFileServerRpc request = new CheckMoveFileServerRpc(
                        destinationDirectory,
                        sourcePath,
                        destinationFileName,
                        window.GetRemoteNetID(),
                        false,
                        true,
                        window.GetActiveUser(),
                        window.GetPID()
                    );
                    Message candidate = await Proxy.Request(
                        () =>
                            client.SendData(
                                Proxy.Converter.Encode(request).ToGameMessage<MessageServer>()
                            ),
                        (candidate) =>
                        {
                            if (candidate is SendPendingFoldersClientRpc pendingFolders)
                            {
                                if (
                                    pendingFolders.ZipEndCopy == null
                                    || pendingFolders.ZipEndCopy.Length == 0
                                )
                                    return true;

                                List<HelperScript.HelperCopyEnd> list =
                                    JsonConvert.DeserializeObject<List<HelperScript.HelperCopyEnd>>(
                                        StringCompressor.Unzip(pendingFolders.ZipEndCopy)
                                    );
                                HelperScript.HelperCopyEnd associatedEntry = list.Find(
                                    (item) => item != null && item.windowPID == window.GetPID()
                                );
                                return associatedEntry == null;
                            }

                            return (
                                    candidate is CheckInicioClientRpc
                                    || candidate is FailedDiskClientRpc
                                    || candidate is CloseConnectionClientRpc
                                ) && IsDeliveredTo(candidate, window.GetPID());
                        },
                        RequestTimeoutMs
                    );

                    if (candidate == null)
                    {
                        throw new System.Exception("Timeout waiting for move file candidate");
                    }

                    if (candidate is CloseConnectionClientRpc closeConnection)
                    {
                        throw new System.Exception(
                            "Failed to move file: " + closeConnection.Message
                        );
                    }

                    if (!(candidate is SendPendingFoldersClientRpc))
                    {
                        throw new System.Exception("Unexpected candidate when moving file");
                    }

                    tcs.SetResult(true);
                }
                catch (System.Exception e)
                {
                    tcs.SetException(e);
                }
            });

            return tcs.Task;
        }

        public Task<string> BuildScript(
            string scriptContent,
            string fileName,
            string path = "/",
            string user = ContextRegistry.RootUser,
            bool isImportable = false
        )
        {
            if (isDisposeComplete)
                return Task.FromException<string>(
                    new System.Exception("WindowHandler is disposed")
                );
            if (isCloseComplete)
                return Task.FromException<string>(new System.Exception("WindowHandler is closed"));

            TaskCompletionSource<string> tcs = new TaskCompletionSource<string>();

            ThreadingHelper.Instance.StartSyncInvoke(async () =>
            {
                try
                {
                    BuildScriptServerRpc request = new BuildScriptServerRpc(
                        path,
                        fileName,
                        StringCompressor.Zip(scriptContent),
                        isImportable,
                        user,
                        window.GetPID()
                    );
                    Message candidate = await Proxy.Request(
                        () =>
                            client.SendData(
                                Proxy.Converter.Encode(request).ToGameMessage<MessageServer>()
                            ),
                        (candidate) =>
                        {
                            return (
                                    candidate is ShowNotificationClientRpc
                                    || candidate is CloseConnectionClientRpc
                                ) && IsDeliveredTo(candidate, window.GetPID());
                        },
                        RequestTimeoutMs
                    );

                    if (candidate == null)
                    {
                        throw new System.Exception("Timeout waiting for build script candidate");
                    }

                    if (candidate is CloseConnectionClientRpc closeConnection)
                    {
                        throw new System.Exception(
                            "Failed to build script: " + closeConnection.Message
                        );
                    }

                    ShowNotificationClientRpc notification = (ShowNotificationClientRpc)candidate;

                    tcs.SetResult(notification.Message);
                }
                catch (System.Exception e)
                {
                    tcs.SetException(e);
                }
            });

            return tcs.Task;
        }

        /// <param name="timeoutMs">
        /// <see cref="System.Threading.Timeout.Infinite"/> disables the timeout.
        /// </param>
        public Task WaitForPrompt(int timeoutMs)
        {
            if (isDisposeComplete)
                return Task.FromException(new System.Exception("WindowHandler is disposed"));
            if (isCloseComplete)
                return Task.FromException(new System.Exception("WindowHandler is closed"));
            if (!(window is Terminal))
                return Task.FromException(new System.Exception("Window is not a terminal"));
            return prompt.Wait(timeoutMs);
        }

        public Task<ScriptExecutionResult> RunScriptInTerminal(string command)
        {
            if (isDisposeComplete)
                return Task.FromException<ScriptExecutionResult>(
                    new System.Exception("WindowHandler is disposed")
                );
            if (isCloseComplete)
                return Task.FromException<ScriptExecutionResult>(
                    new System.Exception("WindowHandler is closed")
                );

            TaskCompletionSource<ScriptExecutionResult> tcs =
                new TaskCompletionSource<ScriptExecutionResult>();

            ThreadingHelper.Instance.StartSyncInvoke(async () =>
            {
                try
                {
                    await WaitForPrompt(RequestTimeoutMs);

                    prompt.Reset();
                    InputUserServerRpc inputUserRequest = new InputUserServerRpc(
                        StringCompressor.Zip(command),
                        window.GetPID()
                    );
                    client.SendData(
                        Proxy.Converter.Encode(inputUserRequest).ToGameMessage<MessageServer>()
                    );

                    Logger.Log($"Sent command to terminal: {command}");

                    await WaitForPrompt(System.Threading.Timeout.Infinite);

                    var result = new ScriptExecutionResult { Output = outputBuffer };
                    outputBuffer = "";

                    tcs.SetResult(result);
                }
                catch (System.Exception e)
                {
                    tcs.SetException(e);
                }
            });

            return tcs.Task;
        }

        public Task<bool> Close()
        {
            if (isDisposeComplete)
                return Task.FromException<bool>(new System.Exception("WindowHandler is disposed"));
            if (isCloseComplete)
                return Task.FromResult(true);

            TaskCompletionSource<bool> tcs = new TaskCompletionSource<bool>();

            ThreadingHelper.Instance.StartSyncInvoke(() =>
            {
                try
                {
                    window.CloseTaskBar();
                    tcs.SetResult(true);
                }
                catch (System.Exception e)
                {
                    tcs.SetException(e);
                }
            });

            return tcs.Task;
        }

        public async Task Dispose()
        {
            if (isDisposeComplete)
                return;
            await Close();
            isDisposeComplete = true;
            Proxy.UnregisterMessageListener(ReceiveMessage);
        }
    }

    public class ScriptExecutionResult
    {
        public string Output { get; set; } = "";
    }
}
