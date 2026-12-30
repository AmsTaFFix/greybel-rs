using System;
using System.Collections.Concurrent;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using GreyHackMessageHook.Payloads;
using GreyHackMessageHook.Protocol.Provider;
using HarmonyLib;
using Miniscript;
using NetworkMessages;
using static HelperScript;

namespace GreyHackMessageHook.Greybel
{
    public class RuntimeMetadata
    {
        public class MachineInfo
        {
            public readonly RuntimeMetadata metadata;
            public readonly TAC.Machine vm;

            public MachineInfo(RuntimeMetadata metadata, TAC.Machine vm)
            {
                this.metadata = metadata;
                this.vm = vm;
            }

            private TAC.Line GetCurrentCode(TAC.Context context)
            {
                if (context.code.Count == 0)
                {
                    return null;
                }

                int idx = context.done ? context.lineNum - 1 : context.lineNum;
                TAC.Line line = context.code[idx];

                if ((int)line.op == (int)Op.DebuggerCheck)
                {
                    idx = context.lineNum + 1;
                }

                if (idx < 0)
                {
                    return context.code[0];
                }
                else if (idx >= context.code.Count)
                {
                    return context.code[context.code.Count - 1];
                }

                return context.code[idx];
            }

            public List<StackItem> GetStackTrace()
            {
                List<StackItem> result = new List<StackItem>();
                Stack<TAC.Context> vmStack =
                    RelevantGameMemberTable.MachineStack.GetValue(vm) as Stack<TAC.Context>;

                foreach (TAC.Context context in vmStack)
                {
                    TAC.Line line = GetCurrentCode(context);
                    string opName;

                    if ((int)line.op < 1000)
                    {
                        opName = Enum.GetName(typeof(TAC.Line.Op), (int)line.op);
                    }
                    else
                    {
                        opName = Enum.GetName(typeof(Op), (int)line.op);
                    }

                    var loc = context.GetSourceLoc();
                    if (loc == null)
                        continue;
                    result.Add(
                        new StackItem(
                            opName,
                            loc.context,
                            loc.lineNum,
                            metadata.IsProgramFile(loc.context)
                        )
                    );
                }

                return result;
            }
        }

        public int tempNumOffset = 0;
        public readonly Miniscript.Interpreter Interpreter;
        public readonly CallProfiler Profiler;
        public readonly string ContextId;
        public readonly ConcurrentDictionary<TAC.Machine, MachineInfo> machines =
            new ConcurrentDictionary<TAC.Machine, MachineInfo>();

        public bool activeBreakpoint = false;

        public int? stopDepth = null;

        public Evaluation pendingEvaluation = null;

        public class Evaluation
        {
            public const string Variable = "__greybel_evaluation";

            public TAC.Context context;
            public bool expression;
        }

        public List<DebugFrame> GetFrames(TAC.Context context)
        {
            var frames = new List<DebugFrame>();
            TAC.Context[] contexts = TacContextAccessor.GetStack(context).ToArray();
            for (int index = 0; index < contexts.Length; index++)
            {
                TAC.Context frame = contexts[index];

                SourceLoc location = TacContextAccessor.GetExecutionLocation(frame);
                if (location == null)
                    continue;
                bool isFile = index == contexts.Length - 1 || TacContextAccessor.IsFork(frame);
                SourceLoc start = frame.code.Count > 0 ? frame.code[0].location : null;
                frames.Add(
                    new DebugFrame(
                        isFile || start == null
                            ? GetFileName(location.context)
                            : "function " + GetFileName(start.context) + ":" + start.lineNum,
                        location.context,
                        location.lineNum,
                        DebugValueTree.CreateEntries(frame.variables)
                    )
                );
            }
            return frames;
        }

        private static string GetFileName(string filePath)
        {
            if (filePath == null)
                return "";
            int slash = filePath.LastIndexOf('/');
            return slash == -1 ? filePath : filePath.Substring(slash + 1);
        }

        public string StartEvaluation(TAC.Context context, string code)
        {
            List<TAC.Line> lines;
            bool expression = true;
            try
            {
                lines = Compile(Evaluation.Variable + " = (" + code + ")");
            }
            catch (MiniscriptException)
            {
                expression = false;
                try
                {
                    lines = Compile(code);
                }
                catch (MiniscriptException ex)
                {
                    return ex.Message;
                }
            }
            TAC.Context evaluation = TacContextAccessor.ForkWithNewCode(context, lines);
            TacContextAccessor.GetStack(context).Push(evaluation);
            context.lineNum--;
            pendingEvaluation = new Evaluation { context = context, expression = expression };
            return null;
        }

        private List<TAC.Line> Compile(string code)
        {
            Parser parser = new Parser(false, tempNumOffset);
            parser.Parse(code);
            tempNumOffset = parser.GetCurrentTempNum();
            return parser.GetCode();
        }

        public void FinishEvaluation(PlayerServer player)
        {
            Evaluation evaluation = pendingEvaluation;
            pendingEvaluation = null;
            byte[] value = new byte[0];
            bool hasValue = false;
            ValMap variables = evaluation.context.variables;
            var key = new ValString(Evaluation.Variable);
            if (
                evaluation.expression
                && variables != null
                && variables.map.TryGetValue(key, out Value result)
            )
            {
                variables.map.Remove(key);
                value = GreyHackMessageHook.Game.StringCompressor.Zip(
                    ContextPayloadTable.Value.Write(DebugValueTree.CreateNode(result))
                );
                hasValue = true;
            }
            PlayerServerEx.SendData(
                new ContextEvaluationRpc(ContextId, false, "", hasValue, value),
                player
            );
        }

        public void CancelEvaluation(PlayerServer player)
        {
            if (pendingEvaluation == null || player == null)
            {
                return;
            }
            pendingEvaluation = null;
            PlayerServerEx.SendData(
                new ContextEvaluationRpc(
                    ContextId,
                    true,
                    "The program ended during the evaluation.",
                    false,
                    new byte[0]
                ),
                player
            );
        }

        public bool FailEvaluation(string error, PlayerServer player)
        {
            Evaluation evaluation = pendingEvaluation;
            if (evaluation == null)
            {
                return false;
            }
            pendingEvaluation = null;
            Stack<TAC.Context> machines = TacContextAccessor.GetStack(evaluation.context);
            while (machines.Count > 0 && machines.Peek() != evaluation.context)
            {
                machines.Pop();
            }
            evaluation.context.lineNum++;
            evaluation.context.variables?.map.Remove(new ValString(Evaluation.Variable));
            evaluation.context.vm.pause = true;
            PlayerServerEx.SendData(
                new ContextEvaluationRpc(ContextId, true, error, false, new byte[0]),
                player
            );
            return true;
        }

        public RuntimeMetadata(string contextId, Miniscript.Interpreter interpreter)
        {
            this.ContextId = contextId;
            this.Interpreter = interpreter;
            this.Profiler = ContextRegistry.GetContext(contextId)?.Profiler;
            AddVM(interpreter.vm);
        }

        public RuntimeMetadata(
            string contextId,
            Miniscript.Interpreter interpreter,
            string filePath
        )
        {
            this.ContextId = contextId;
            this.Interpreter = interpreter;
            this.Profiler = ContextRegistry.GetContext(contextId)?.Profiler;
            this.FilePath = filePath;
            AddVM(interpreter.vm);
        }

        public readonly string FilePath;

        public bool IsProgramFile(string path)
        {
            if (path == FilePath)
            {
                return true;
            }

            SourceMap sourceMap = ContextRegistry.GetContext(ContextId)?.SourceMap;

            return sourceMap != null && sourceMap.Sources.Contains(path);
        }

        public void AddVM(TAC.Machine vm)
        {
            machines[vm] = new MachineInfo(this, vm);
            CallProfilerRegistry.Register(vm, Profiler);
        }

        public MachineInfo PeekVM(TAC.Machine vm)
        {
            if (!machines.ContainsKey(vm))
            {
                return null;
            }

            return machines[vm];
        }

        public List<StackItem> GetStackTrace()
        {
            List<StackItem> result = new List<StackItem>();

            if (Interpreter.vm == null)
            {
                return result;
            }

            List<TAC.Machine> pendingVms = (
                RelevantGameMemberTable.HelperScriptVmList.GetValue(Interpreter.hostData)
                as List<HelperVmState>
            ).ConvertAll<TAC.Machine>(state => state.vm);
            List<TAC.Machine> vmList = new List<TAC.Machine>() { Interpreter.vm };

            vmList.AddRange(pendingVms);

            foreach (TAC.Machine vm in vmList)
            {
                var metadataRoot = machines[vm];
                result.AddRange(metadataRoot.GetStackTrace());
            }

            return result;
        }
    }

    public static class RuntimeMetadataRegistry
    {
        public static readonly ConcurrentDictionary<
            Miniscript.Interpreter,
            RuntimeMetadata
        > Entries = new ConcurrentDictionary<Miniscript.Interpreter, RuntimeMetadata>();

        public static void Register(Miniscript.Interpreter interpreter, RuntimeMetadata metadata)
        {
            Entries.TryAdd(interpreter, metadata);
        }

        public static RuntimeMetadata GetMetadata(Miniscript.Interpreter interpreter)
        {
            RuntimeMetadata result = null;
            Entries.TryGetValue(interpreter, out result);
            return result;
        }

        public static RuntimeMetadata GetMetadata(TAC.Machine vm)
        {
            RuntimeMetadata result = null;
            Entries.TryGetValue((Miniscript.Interpreter)vm.interpreter.Target, out result);
            return result;
        }

        public static RuntimeMetadata GetMetadata(TAC.Context context)
        {
            RuntimeMetadata result = null;
            Entries.TryGetValue((Miniscript.Interpreter)context.vm.interpreter.Target, out result);
            return result;
        }

        public static RuntimeMetadata.MachineInfo GetMachineInfo(Miniscript.Interpreter interpreter)
        {
            var metadataRoot = GetMetadata(interpreter);
            return metadataRoot?.PeekVM(interpreter.vm);
        }

        public static RuntimeMetadata.MachineInfo GetMachineInfo(TAC.Machine vm)
        {
            var interpreter = (Miniscript.Interpreter)vm.interpreter.Target;
            var metadataRoot = GetMetadata(interpreter);
            return metadataRoot?.PeekVM(vm);
        }

        public static bool Dispose(Miniscript.Interpreter interpreter)
        {
            if (!Entries.TryRemove(interpreter, out RuntimeMetadata metadata))
            {
                return false;
            }
            foreach (TAC.Machine vm in metadata.machines.Keys)
            {
                CallProfilerRegistry.Unregister(vm, metadata.Profiler);
            }
            return true;
        }
    }

    [HarmonyPatch(typeof(Miniscript.Interpreter))]
    public static class MiniscriptInterpreterPatch
    {
        [HarmonyPrefix]
        [HarmonyPatch("Compile")]
        static bool CompilePrefix(GreyInterpreter __instance)
        {
            Logger.Log("Compile - Start");
            if (__instance.vm != null)
            {
                return false;
            }
            string source =
                RelevantGameMemberTable.InterpreterSource.GetValue(__instance) as string;
            Interpreter greybelInstance = __instance as Interpreter;
            bool program = greybelInstance != null && !greybelInstance.HasCompiledProgram;
            ContextRegistry.ContextProcess process = program
                ? ContextRegistry.GetContext(greybelInstance.ContextId)
                : null;
            ProgramBinary binary = program
                ? new ProgramBinary(process?.SourceMap, process?.StrictMode ?? false)
                : ProgramBinaryTable.Find(source);

            if (greybelInstance == null && binary == null)
            {
                return true;
            }

            Parser currentParser =
                RelevantGameMemberTable.InterpreterParser.GetValue(__instance) as Parser;
            if (currentParser == null)
            {
                currentParser =
                    greybelInstance != null ? new Parser(greybelInstance.DebugMode) : new Parser();
                RelevantGameMemberTable.InterpreterParser.SetValue(__instance, currentParser);
            }
            currentParser.sourceMap = binary?.SourceMap;
            currentParser.isExternal = program;
            currentParser.debuggerStatements = binary != null && !binary.StrictMode;
            if (currentParser.isExternal)
            {
                currentParser.FilePath = greybelInstance.ProgramFilePath;
                greybelInstance.HasCompiledProgram = true;
            }
            try
            {
                // As in the game, launched-program lines are attributed to the generated lines that replaced imports.
                if (currentParser.isExternal)
                {
                    currentParser.Parse(source, replMode: false);
                }
                else
                {
                    currentParser.Parse(source, replMode: false, __instance.helperImport);
                }
                TAC.Machine vm = currentParser.CreateVM(__instance.standardOutput);
                vm.interpreter = new WeakReference(__instance);
                __instance.vm = vm;

                if (__instance is Interpreter greybelInterpreterInstance)
                {
                    RuntimeMetadata metadata = RuntimeMetadataRegistry.GetMetadata(__instance);

                    if (metadata != null)
                    {
                        metadata.tempNumOffset = currentParser.GetCurrentTempNum();
                        metadata.AddVM(__instance.vm);
                        Logger.Log("Compile - Register to existing greybel related metadata");

                        if (!currentParser.isExternal)
                        {
                            ContextRegistry.ContextProcess contextProcess =
                                ContextRegistry.GetContext(metadata.ContextId);
                            PlayerServerEx.SendData(
                                ResponseFactory.CreateContextOpenInternalFile(
                                    metadata.ContextId,
                                    currentParser.FilePath,
                                    source
                                ),
                                contextProcess.Player
                            );
                        }
                    }
                    else
                    {
                        metadata = new RuntimeMetadata(
                            greybelInterpreterInstance.ContextId,
                            __instance,
                            currentParser.FilePath
                        );
                        metadata.tempNumOffset = currentParser.GetCurrentTempNum();

                        Logger.Log("Compile - Register new greybel related metadata");
                        RuntimeMetadataRegistry.Register(__instance, metadata);
                    }
                }
            }
            catch (MiniscriptException error)
            {
                if (error is CompilerException compilerException)
                {
                    Logger.LogError(
                        "Compile - Exception "
                            + error.Message
                            + " at line "
                            + compilerException.location.lineNum
                    );
                }
                else
                {
                    Logger.LogError("Compile - Exception: " + error.Message);
                }
                RelevantGameMemberTable.InterpreterReportError.Invoke(
                    __instance,
                    new object[] { error }
                );
                if (__instance.vm == null)
                {
                    RelevantGameMemberTable.InterpreterParser.SetValue(__instance, null);
                }
            }

            return false;
        }
    }

    [HarmonyPatch(typeof(GreyInterpreter))]
    public static class GreyInterpreterPatch
    {
        [HarmonyPrefix]
        [HarmonyPatch("SendMessage")]
        static bool SendMessagePrefix(GreyInterpreter __instance, MessageProcess messageProcess)
        {
            StreamWriter writer =
                RelevantGameMemberTable.InterpreterWriter.GetValue(__instance) as StreamWriter;

            if (writer.BaseStream == null)
            {
                Logger.Log("Writer is inactive. Therefore blocking any communication");
                return false;
            }
            if (messageProcess.Method == IdProcess.Print && __instance is Interpreter interpreter)
            {
                interpreter.PublishWork();
            }
            return true;
        }
    }

    /// <summary>
    /// gh-src/GreyInterpreter.cs: <c>WaitGuiEvent</c> blocks the script thread until a window event arrives, as
    /// <c>WaitInput</c> does, so the run reports the input-wait phase meanwhile. Games before 0.9.7442 lack it and skip
    /// the patch.
    /// </summary>
    [HarmonyPatch]
    public static class GreyInterpreterWaitGuiEventPatch
    {
        [HarmonyPrepare]
        static bool HasTarget()
        {
            return RelevantGameMemberTable.InterpreterWaitGuiEvent != null;
        }

        [HarmonyTargetMethod]
        static MethodBase FindTarget()
        {
            return RelevantGameMemberTable.InterpreterWaitGuiEvent;
        }

        [HarmonyPrefix]
        static void WaitGuiEventPrefix(GreyInterpreter __instance)
        {
            (__instance as Interpreter)?.SetInputWait(true);
        }

        [HarmonyPostfix]
        static void WaitGuiEventPostfix(GreyInterpreter __instance)
        {
            (__instance as Interpreter)?.SetInputWait(false);
        }
    }

    public class Interpreter : GreyInterpreter
    {
        public string ContextId;
        public bool DebugMode;

        public readonly string ProgramFilePath;

        public bool HasCompiledProgram;

        public List<string> Params;
        public List<SourceLoc> lastStackTrace;

        public bool PrintsCallStack;

        private CallProfiler profiler;
        private long workTicks;
        private long awaitTicks;
        private volatile bool hasInputWait;
        private long sliceStart;
        private bool isSliceActive;

        public Interpreter(
            string contextId,
            bool debugMode,
            FilePath filePath,
            string source,
            string playerId,
            string computerId,
            string playerComputerId,
            CustomVector.Vector2 posNodoPlayer,
            HelperConfigInterpreter helperConfigInterpreter,
            string serialCpuSockets,
            string defaultBashId
        )
            : base(
                source,
                playerId,
                computerId,
                playerComputerId,
                posNodoPlayer,
                helperConfigInterpreter,
                serialCpuSockets,
                defaultBashId
            )
        {
            this.DebugMode = debugMode;
            this.ProgramFilePath = filePath.ToFullPath();
            this.ContextId = contextId;
        }

        public void AddAwaitTicks(long ticks)
        {
            awaitTicks += ticks;
        }

        public bool HasInputWait()
        {
            return hasInputWait;
        }

        public void SetInputWait(bool value)
        {
            hasInputWait = value;
        }

        /// <summary>
        /// Publishes the time the program ran since its previous terminal update. <c>wait</c> and <c>user_input</c>
        /// block inside a slice, so their time is subtracted; a print can come in the middle of a slice.
        /// </summary>
        public void PublishWork()
        {
            long now = System.Diagnostics.Stopwatch.GetTimestamp();
            long ticks = workTicks - awaitTicks;
            if (isSliceActive)
            {
                ticks += now - sliceStart;
                sliceStart = now;
            }
            workTicks = 0;
            awaitTicks = 0;
            if (ticks < 0)
            {
                ticks = 0;
            }
            if (ContextId != null)
            {
                Proxy.Publish(
                    new ContextWorkRpc(
                        ContextId,
                        ticks * 1000000L / System.Diagnostics.Stopwatch.Frequency
                    )
                );
            }
        }

        public override void RunUntilDone(double timeLimit, bool returnEarly)
        {
            try
            {
                if (vm == null)
                {
                    Compile();
                    if (vm == null)
                    {
                        return;
                    }
                    if (Params != null)
                    {
                        vm.globalContext.SetVar(
                            "params",
                            new ValList(Params.ConvertAll(param => (Value)new ValString(param)))
                        );
                        Params = null;
                    }
                }
                double runTime = vm.runTime;
                vm.yielding = false;
                profiler = CallProfilerRegistry.Active ? CallProfilerRegistry.Get(vm) : null;
                profiler?.ResumeSlice();
                sliceStart = System.Diagnostics.Stopwatch.GetTimestamp();
                isSliceActive = true;
                try
                {
                    while (
                        !vm.done && !vm.yielding && !vm.pause && !(vm.runTime - runTime > timeLimit)
                    )
                    {
                        vm.Step();
                        if (returnEarly && vm.GetTopContext().partialResult != null)
                        {
                            break;
                        }
                    }
                }
                finally
                {
                    workTicks += System.Diagnostics.Stopwatch.GetTimestamp() - sliceStart;
                    isSliceActive = false;
                }
                profiler?.PauseSlice();
            }
            catch (Exception ex)
            {
                profiler?.PauseSlice();
                if (ex is MiniscriptException evaluationError && FailEvaluation(evaluationError))
                {
                    return;
                }
                hostData.scriptCrash = true;
                if (ex is MiniscriptException error)
                {
                    lastStackTrace =
                        vm == null
                            ? null
                            : TacContextAccessor
                                .GetStack(vm)
                                .Select(TacContextAccessor.GetExecutionLocation)
                                .ToList();
                    ReportError(error);
                    Stop();
                    return;
                }
                if (ex is OutOfMemoryException)
                {
                    hostData.CancelScript();
                    return;
                }
                _ = currentPath;
                UnityEngine.Debug.LogException(ex);
                if (vm != null)
                {
                    vm.Stop();
                }
            }
        }

        private bool FailEvaluation(MiniscriptException error)
        {
            RuntimeMetadata metadata = RuntimeMetadataRegistry.GetMetadata(this);
            ContextRegistry.ContextProcess process = ContextRegistry.GetContext(ContextId);
            return metadata != null
                && process != null
                && metadata.FailEvaluation(error.Description(), process.Player);
        }

        protected override void ReportError(MiniscriptException error)
        {
            errorOutput(error.Description());
            ContextRegistry.GetContext(ContextId)?.ReportError(error);

            if (PrintsCallStack && lastStackTrace != null)
            {
                foreach (var loc in lastStackTrace)
                {
                    if (loc == null)
                        continue;
                    errorOutput("  " + loc.context + ":" + loc.lineNum);
                }
            }
        }
    }
}
