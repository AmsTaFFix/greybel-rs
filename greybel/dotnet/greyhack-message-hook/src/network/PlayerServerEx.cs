using System;
using System.Collections.Generic;
using System.IO;
using System.Net.Sockets;
using BepInEx;
using GreyHackMessageHook.Game;
using GreyHackMessageHook.Greybel;
using GreyHackMessageHook.Payloads;
using GreyHackMessageHook.Protocol.Provider;
using HarmonyLib;
using Miniscript;
using NetworkMessages;
using Newtonsoft.Json;
using Typeport.Duplex;
using Message = Typeport.Duplex.Message;
#if BEPINEX6
using BepInEx.Unity.Mono;
#endif

namespace GreyHackMessageHook
{
    public static class PlayerServerEx
    {
        private const int StepInto = 0;
        private const int StepOver = 1;
        private const int StepOut = 2;
        public static PlayerServer Current { get; private set; }

        public static void ReceiveData(PlayerServer server)
        {
            Current = server;
            Stream stream = (Stream)RelevantGameMemberTable.PlayerServerStream.GetValue(server);
            try
            {
                string line;
                while ((line = RpcFrame.Read(stream, RpcFrame.MaxPayloadBytes)) != null)
                {
                    try
                    {
                        Logger.LogMessage("PlayerServerEx - Received message: ", line);
                        RawMessage message = RawMessage.Parse(line);

                        // Asynchronous processing makes saves contend for the computer lock in 100 ms intervals.
                        if (!Proxy.Converter.IsExtension(message, Role.Client))
                        {
                            ProcessReceivedData(message, server);
                            continue;
                        }

                        ThreadingHelper.Instance.StartAsyncInvoke(() =>
                        {
                            ProcessReceivedData(message, server);
                            return null;
                        });
                    }
                    catch (Exception error)
                    {
                        Logger.LogError(error);
                    }
                }
            }
            catch (IOException ex)
            {
                if (ex.InnerException == null)
                {
                    Logger.LogError(ex);
                }
                else if (!(ex.InnerException is SocketException ex2))
                {
                    Logger.LogError(ex.InnerException);
                }
                else if (ex2.SocketErrorCode == SocketError.Interrupted)
                {
                    Logger.Log("Server: client connection interrupted");
                }
                else
                {
                    Logger.LogError("A SocketException occurred: " + ex2.SocketErrorCode);
                }
            }
            finally
            {
                server?.OnDisconnect();
                Logger.Log("Server: client connection closed");
            }
        }

        public static void SendData(RawMessage message, PlayerServer server)
        {
            object lockWrite = RelevantGameMemberTable.PlayerServerLockWrite.GetValue(server);
            Stream stream = (Stream)RelevantGameMemberTable.PlayerServerStream.GetValue(server);
            byte[] bytes = RpcFrame.Serialize(message.ToObject<Newtonsoft.Json.Linq.JObject>());

            lock (lockWrite)
            {
                if ((bool)RelevantGameMemberTable.PlayerServerSocketClose.GetValue(server))
                {
                    return;
                }
                try
                {
                    Logger.Log("PlayerServerEx - SendData");
                    stream.Write(bytes, 0, bytes.Length);
                }
                catch (IOException ex)
                {
                    if (ex.InnerException == null)
                    {
                        Logger.LogError(ex);
                        return;
                    }
                    if (!(ex.InnerException is SocketException ex2))
                    {
                        Logger.LogError(ex.InnerException);
                        return;
                    }
                    if (ex2.SocketErrorCode == SocketError.Interrupted)
                    {
                        Logger.Log("SendData: client connection interrupted");
                    }
                    else
                    {
                        Logger.LogError(
                            "SendData: A SocketException occurred: " + ex2.SocketErrorCode
                        );
                    }
                    RelevantGameMemberTable.PlayerServerSocketClose.SetValue(server, true);
                    server.greyScriptHelper.KillAllScripts();
                }
            }
        }

        public static void SendData(Message message, PlayerServer server)
        {
            SendData(Proxy.Converter.Encode(message), server);
        }

        public static void ProcessReceivedData(RawMessage raw, PlayerServer server)
        {
            if (!Proxy.Converter.IsExtension(raw, Role.Client))
            {
                RelevantGameMemberTable.PlayerServerProcessReceivedData.Invoke(
                    server,
                    new object[] { raw.ToGameMessage<MessageServer>() }
                );
                return;
            }

            Logger.Log("PlayerServerEx - ProcessReceivedData: " + raw);

            Message message = null;

            try
            {
                message = Proxy.Converter.Decode(raw, Role.Client);

                switch (message)
                {
                    case CreateContextRpc request:
                    {
                        string source = StringCompressor.Unzip(request.Source);
                        List<Breakpoint> breakpoints = new List<Breakpoint>(
                            ContextPayloadTable.Breakpoints.Read(
                                StringCompressor.Unzip(request.Breakpoints),
                                new List<Breakpoint>()
                            )
                        );
                        List<string> parameters = new List<string>(
                            ContextPayloadTable.Parameters.Read(
                                StringCompressor.Unzip(request.Params),
                                new List<string>()
                            )
                        );
                        SourceMap sourceMap = SourceMap.CreateFromLineMap(
                            ContextPayloadTable.SourceMap.Read(
                                StringCompressor.Unzip(request.SourceMap),
                                new Payloads.LineMap()
                            )
                        );
                        PlayerComputer computer = server.GetComputer();
                        ContextRegistry.CreateContext(
                            request.ContextId,
                            request.DebugMode,
                            server,
                            request.Basepath,
                            request.Filepath,
                            request.ProgramName,
                            source,
                            sourceMap,
                            request.StrictMode,
                            parameters,
                            computer,
                            breakpoints,
                            profile: request.Profile,
                            profileLines: request.ProfileLines,
                            capture: (
                                request.CaptureWidth,
                                request.CaptureHeight,
                                request.CaptureFrames
                            ),
                            hasTerminalExtension: request.HasTerminalExtension
                        );
                        ContextRegistry.ContextProcess process = ContextRegistry.GetContext(
                            request.ContextId
                        );
                        SendData(
                            new ContextCreationRpc(
                                request.ContextId,
                                process.Pid,
                                StreamingModeSettings.FindNames()
                            ),
                            server
                        );

                        break;
                    }
                    case ContextRuntimeStateServerRpc request:
                    {
                        ContextRegistry.ContextProcess process = ContextRegistry.GetContext(
                            request.ContextId
                        );

                        if (process != null)
                        {
                            process.Post(() =>
                            {
                                var context =
                                    process.AppController.AppInstance.Interpreter.vm.GetTopContext();
                                var metadata = RuntimeMetadataRegistry.GetMetadata(
                                    context.interpreter
                                );
                                var stackTrace = metadata.GetStackTrace();

                                SendData(
                                    ResponseFactory.CreateContextRuntimeState(
                                        request.ContextId,
                                        new List<ValMap>
                                        {
                                            context.root.variables,
                                            context.outerVars,
                                            context.variables,
                                        },
                                        stackTrace
                                    ),
                                    server
                                );
                            });
                        }

                        break;
                    }
                    case ContextDebugModeRpc request:
                    {
                        ContextRegistry.ContextProcess process = ContextRegistry.GetContext(
                            request.ContextId
                        );

                        if (process != null)
                        {
                            process.Post(() =>
                            {
                                var context =
                                    process.AppController.AppInstance.Interpreter.vm.GetTopContext();
                                var metadata = RuntimeMetadataRegistry.GetMetadata(
                                    context.interpreter
                                );
                                bool shouldResume = metadata.activeBreakpoint;
                                if (request.ActiveBreakpoint)
                                {
                                    if (!metadata.activeBreakpoint)
                                    {
                                        metadata.activeBreakpoint = true;
                                        context.vm.pause = true;
                                        List<DebugFrame> frames = metadata.GetFrames(context);
                                        DebugFrame frame = frames[0];
                                        SendData(
                                            ResponseFactory.CreateContextBreakpoint(
                                                request.ContextId,
                                                frame.Filepath,
                                                frame.LineNum,
                                                frames,
                                                DebugValueTree.CreateEntries(
                                                    context.root.variables
                                                ),
                                                false
                                            ),
                                            server
                                        );
                                    }
                                    return;
                                }

                                metadata.activeBreakpoint = false;
                                metadata.stopDepth = null;

                                if (shouldResume)
                                {
                                    process.AppController.AppInstance.Interpreter.Resume();
                                }
                            });
                        }

                        break;
                    }
                    case ContextInjectCodeRpc request:
                    {
                        string source = StringCompressor.Unzip(request.Source);
                        ContextRegistry.ContextProcess process = ContextRegistry.GetContext(
                            request.ContextId
                        );

                        if (process != null)
                        {
                            process.Post(() =>
                            {
                                var context =
                                    process.AppController.AppInstance.Interpreter.vm.GetTopContext();
                                var metadata = RuntimeMetadataRegistry.GetMetadata(
                                    context.interpreter
                                );

                                TacContextAccessor.InjectCode(context, source);

                                context.lineNum--;
                                process.AppController.AppInstance.Interpreter.Resume();
                            });
                        }

                        break;
                    }
                    case ContextStepRpc request:
                    {
                        ContextRegistry.ContextProcess process = ContextRegistry.GetContext(
                            request.ContextId
                        );

                        if (process != null)
                        {
                            process.Post(() =>
                            {
                                var context =
                                    process.AppController.AppInstance.Interpreter.vm.GetTopContext();
                                var metadata = RuntimeMetadataRegistry.GetMetadata(
                                    context.interpreter
                                );

                                if (metadata.activeBreakpoint && metadata.pendingEvaluation == null)
                                {
                                    int depth = TacContextAccessor.GetStack(context).Count;
                                    metadata.activeBreakpoint = false;

                                    metadata.stopDepth =
                                        request.Mode == StepOver ? depth
                                        : request.Mode == StepOut ? depth - 1
                                        : int.MaxValue;
                                    process.AppController.AppInstance.Interpreter.Resume();
                                }
                            });
                        }

                        break;
                    }
                    case ContextPassBreakpointRpc request:
                    {
                        ContextRegistry.ContextProcess process = ContextRegistry.GetContext(
                            request.ContextId
                        );

                        if (process != null)
                        {
                            process.Post(() =>
                            {
                                var context =
                                    process.AppController.AppInstance.Interpreter.vm.GetTopContext();
                                var metadata = RuntimeMetadataRegistry.GetMetadata(
                                    context.interpreter
                                );

                                if (metadata.activeBreakpoint && metadata.pendingEvaluation == null)
                                {
                                    metadata.activeBreakpoint = false;
                                    process.AppController.AppInstance.Interpreter.Resume();
                                }
                            });
                        }

                        break;
                    }
                    case ContextSetBreakpointsRpc request:
                    {
                        ContextRegistry.ContextProcess process = ContextRegistry.GetContext(
                            request.ContextId
                        );

                        if (process != null)
                        {
                            List<Breakpoint> breakpoints = new List<Breakpoint>(
                                ContextPayloadTable.Breakpoints.Read(
                                    StringCompressor.Unzip(request.Breakpoints),
                                    new List<Breakpoint>()
                                )
                            );

                            process.Post(() => process.Breakpoints = breakpoints);
                        }

                        break;
                    }
                    case ContextEvaluateRpc request:
                    {
                        ContextRegistry.ContextProcess process = ContextRegistry.GetContext(
                            request.ContextId
                        );

                        if (process == null)
                        {
                            break;
                        }

                        process.Post(() =>
                        {
                            var context =
                                process.AppController.AppInstance.Interpreter.vm.GetTopContext();
                            var metadata = RuntimeMetadataRegistry.GetMetadata(context.interpreter);

                            if (!metadata.activeBreakpoint || metadata.pendingEvaluation != null)
                            {
                                SendData(
                                    new ContextEvaluationRpc(
                                        request.ContextId,
                                        true,
                                        "The program runs: code is evaluated where it stopped.",
                                        false,
                                        new byte[0]
                                    ),
                                    server
                                );
                                return;
                            }

                            string error = metadata.StartEvaluation(
                                context,
                                StringCompressor.Unzip(request.Code)
                            );

                            if (error != null)
                            {
                                SendData(
                                    new ContextEvaluationRpc(
                                        request.ContextId,
                                        true,
                                        error,
                                        false,
                                        new byte[0]
                                    ),
                                    server
                                );
                                return;
                            }

                            process.AppController.AppInstance.Interpreter.Resume();
                        });
                        break;
                    }
                    case DisposeContextRpc request:
                    {
                        ContextRegistry.Stop(request.ContextId);
                        break;
                    }
                }
            }
            catch (ModeRefusal refusal)
            {
                SendData(RequestPolicy.CreateRefusal(message, refusal.Message), server);
            }
            catch (Exception ex)
            {
                Logger.LogError(ex);
            }
        }
    }
}
