using System;
using System.Threading.Tasks;
using BepInEx;
using GreyHackMessageHook.Game;
using GreyHackMessageHook.Protocol.Provider;
using NetworkMessages;
using Newtonsoft.Json;
using Typeport.Duplex;
using UnityEngine;
using Message = Typeport.Duplex.Message;
#if BEPINEX6
using BepInEx.Unity.Mono;
#endif

namespace GreyHackMessageHook
{
    public sealed class PlayerClientGame : IGame
    {
        private static PlayerClient Current => Proxy.GetPlayerClient();

        private static bool PublishRefusal(Message request, Action check)
        {
            try
            {
                check();

                return true;
            }
            catch (ModeRefusal refusal)
            {
                Proxy.Publish(RequestPolicy.CreateRefusal(request, refusal.Message));

                return false;
            }
        }

        private static class MessageHandler
        {
            public static void HandlePrepareCommandServerRpc(
                PrepareCommandServerRpc request,
                PlayerClient client
            )
            {
                string[] arguments = JsonConvert.DeserializeObject<string[]>(
                    StringCompressor.Unzip(request.ZipComandoCompleto)
                );

                if (request.TerminalPid == RequestPolicy.InternalBashPid)
                {
                    ThreadingHelper.Instance.StartSyncInvoke(() =>
                    {
                        if (!PublishRefusal(request, ServerAccess.Require))
                        {
                            return;
                        }

                        string line = String.Join(" ", arguments);
                        FileSystem.Carpeta folder = client
                            .player.pc.GetFileSystem()
                            .GetCarpetaUser(request.PropActiveUser);
                        string remoteNetId = client.player.pc.GetID();
                        Logger.Log("Executing command \"" + line + "\" on internal bash");
                        InternalBash.Singleton.ProcesaLinea(
                            line,
                            remoteNetId,
                            folder,
                            request.PropActiveUser
                        );
                    });
                    return;
                }

                ThreadingHelper.Instance.StartSyncInvoke(() =>
                {
                    Ventana window = client.player.GetVentana(request.TerminalPid);

                    if (window == null)
                    {
                        Logger.Log("Unable to find window with PID " + request.TerminalPid);
                        Proxy.Publish(
                            new CloseConnectionClientRpc(
                                request.TerminalPid,
                                "Window is not available!",
                                false
                            )
                        );
                        return;
                    }

                    if (window is Terminal)
                    {
                        Terminal terminal = (Terminal)window;
                        string line = String.Join(" ", arguments);

                        Logger.Log(
                            "Executing command \""
                                + line
                                + "\" on terminal with PID "
                                + request.TerminalPid
                        );
                        terminal.PrintLinea(line);
                    }

                    client.SendData(Proxy.Converter.Encode(request).ToGameMessage<MessageServer>());
                });
            }

            public static void HandleCloseProgramServerRpc(
                CloseProgramServerRpc request,
                PlayerClient client
            )
            {
                ThreadingHelper.Instance.StartSyncInvoke(() =>
                {
                    Ventana window = client.player.GetVentana(request.Pid);

                    if (window == null)
                    {
                        Proxy.Publish(
                            new CloseConnectionClientRpc(
                                RequestPolicy.InternalBashPid,
                                "Window is not available!",
                                false
                            )
                        );
                        return;
                    }

                    window.CloseTaskBar();
                    client.player.pc.CloseProgramClient(request.Pid);
                });
            }
        }

        private static void Dispatch(Message message)
        {
            switch (message)
            {
                case UserLoginServerRpc _:
                    Proxy.Publish(ResponseFactory.CreatePlayerLoad(Current));
                    break;
                case PrepareCommandServerRpc request:
                    MessageHandler.HandlePrepareCommandServerRpc(request, Current);
                    break;
                case CloseProgramServerRpc request:
                    MessageHandler.HandleCloseProgramServerRpc(request, Current);
                    break;
                case HealthCheckRpc _:
                    Proxy.Publish(ResponseFactory.CreateStatus());
                    break;
                case TerminalImageCapabilityRpc _:
                    ThreadingHelper.Instance.StartSyncInvoke(() =>
                    {
                        Proxy.Publish(
                            new TerminalImageSupportRpc(
                                1,
                                SystemInfo.graphicsDeviceType
                                    != UnityEngine.Rendering.GraphicsDeviceType.Null
                            )
                        );
                    });
                    break;
                case ProfileCapabilityRpc _:
                    Proxy.Publish(new ProfileSupportRpc(1));
                    break;
                case CaptureTerminalRpc request:
                    ContextRegistry.CaptureTerminal(request);
                    break;
                case TerminalSizeRpc _:
                    ThreadingHelper.Instance.StartSyncInvoke(() =>
                    {
                        Proxy.Publish(TerminalArea.Measure());
                    });
                    break;
                case TerminalFrameConfigRpc request:
                    ContextRegistry.ConfigureTerminalFrames(request);
                    break;
                case DeploySessionRpc request:
                    DeployRegistry.Start(
                        request.SessionId,
                        StringCompressor.Unzip(request.Script),
                        request.Arguments,
                        request.Title ?? "",
                        Current
                    );
                    break;
                case DeployInputRpc request:
                    DeployRegistry.ReceiveInput(
                        request.SessionId,
                        StringCompressor.Unzip(request.Input)
                    );
                    break;
                case DisposeDeploySessionRpc request:
                    DeployRegistry.Dispose(request.SessionId);
                    break;
                case CreateContextRpc _:
                case ContextRuntimeStateServerRpc _:
                case ContextDebugModeRpc _:
                case ContextStepRpc _:
                case ContextPassBreakpointRpc _:
                case ContextInjectCodeRpc _:
                case ContextSetBreakpointsRpc _:
                case ContextEvaluateRpc _:
                case DisposeContextRpc _:

                    PlayerClientEx.SendData(Proxy.Converter.Encode(message), Current);
                    break;
                case TerminalKeysRpc keys:
                    SendKeys(keys);
                    break;
                case InputUserServerRpc input
                    when TerminalExtension.TerminalExtensionHost.ProcessInputKey(
                        input.TerminalPid,
                        StringCompressor.Unzip(input.ZipLinea)
                    ):
                    break;
                default:
                    if (Proxy.Converter.IsExtension(message))
                    {
                        Proxy.Publish(new InvalidAction());
                        break;
                    }
                    Current.SendData(
                        Proxy.Converter.Encode(message).ToGameMessage<MessageServer>()
                    );
                    break;
            }
        }

        private static void SendKeys(TerminalKeysRpc keys)
        {
            int pid = ContextRegistry.GetContext(keys.ContextId)?.Pid ?? -1;
            bool hasKeyCapture =
                pid != -1 && TerminalExtension.TerminalExtensionHost.ProcessInputKeys(pid, keys);

            if (!hasKeyCapture && pid != -1 && keys.HasPollInput)
            {
                var input = new InputUserServerRpc(StringCompressor.Zip(keys.PollInput), pid);

                Current.SendData(Proxy.Converter.Encode(input).ToGameMessage<MessageServer>());
            }

            Proxy.Publish(new TerminalKeyCaptureRpc(keys.ContextId, hasKeyCapture));
        }

        public void Send(Message message)
        {
            string reason = RequestPolicy.FindRefusalReason(
                message,
                Proxy.Converter.IsExtension(message),
                ServerAccess.ReadMode()
            );

            if (reason != null)
            {
                Proxy.Publish(RequestPolicy.CreateRefusal(message, reason));

                return;
            }

            try
            {
                Dispatch(message);
            }
            catch (ModeRefusal refusal)
            {
                Proxy.Publish(RequestPolicy.CreateRefusal(message, refusal.Message));
            }
            catch (Exception ex)
            {
                Logger.LogError(ex);
                Logger.Log(ex);
            }
        }
    }
}
