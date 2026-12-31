using System;
using System.Collections.Generic;
using System.Linq;
using System.Runtime.CompilerServices;
using GreyHackMessageHook.Payloads;
using HarmonyLib;
using Miniscript;
using Newtonsoft.Json;
using Typeport.Duplex;

namespace GreyHackMessageHook.Greybel
{
    public enum Op
    {
        Debugger = 1005,
        DebuggerCheck = 1013,
        DebuggerNoop = 1014,
    }

    [HarmonyPatch(typeof(TAC.Line))]
    public static class MiniscriptTacLinePatch
    {
        [HarmonyPrefix]
        [HarmonyPatch("ToString")]
        static bool ToStringPrefix(ref string __result, TAC.Line __instance)
        {
            if ((int)__instance.op < 1000)
            {
                return true;
            }

            Op greybelOp = (Op)__instance.op;

            string text = greybelOp switch
            {
                Op.Debugger => $"{__instance.lhs} := debugger",
                Op.DebuggerCheck => $"{__instance.lhs} := debuggerCheck",
                Op.DebuggerNoop => $"{__instance.lhs} := debuggerNoop",
            };

            if (text != null)
            {
                __result = text;
                return false;
            }

            return false;
        }

        [HarmonyPrefix]
        [HarmonyPatch("Evaluate")]
        static bool EvaluatePrefix(
            ref Value __result,
            TAC.Line __instance,
            TAC.Context context,
            ref CallProfiler __state
        )
        {
            __state = null;
            if (__instance.op == TAC.Line.Op.CallIntrinsicA)
            {
                int id = __instance.rhsA.Val(context).IntValue();
                AwaitClock.Start(id, context);
                if (CallProfilerRegistry.Active)
                {
                    __state = CallProfilerRegistry.Get(context.vm);
                    __state?.StartIntrinsic(Intrinsic.GetByID(id).name, context.lineNum);
                }
            }

            if ((int)__instance.op < 1000)
            {
                return true;
            }

            Op greybelOp = (Op)__instance.op;

            RuntimeMetadata metadata = RuntimeMetadataRegistry.GetMetadata(context);

            if (metadata == null)
            {
                UnityEngine.Debug.LogWarning(
                    "Skipping op "
                        + greybelOp.ToString()
                        + ". Cannot find metadata at "
                        + __instance.location.context
                        + ":"
                        + __instance.location.lineNum
                );
                __result = ValNull.instance;
                return false;
            }

            RuntimeMetadata.MachineInfo machineInfo = metadata.PeekVM(context.vm);

            if (machineInfo == null)
            {
                UnityEngine.Debug.LogWarning(
                    "Skipping op "
                        + greybelOp.ToString()
                        + ". Cannot find machineInfo at "
                        + __instance.location.context
                        + ":"
                        + __instance.location.lineNum
                );
                __result = ValNull.instance;
                return false;
            }

            ContextRegistry.ContextProcess contextProcess = ContextRegistry.GetContext(
                metadata.ContextId
            );

            if (contextProcess == null)
            {
                UnityEngine.Debug.LogWarning(
                    "Skipping op "
                        + greybelOp.ToString()
                        + ". Cannot find contextProcess at "
                        + __instance.location.context
                        + ":"
                        + __instance.location.lineNum
                );
                __result = ValNull.instance;
                return false;
            }

            switch (greybelOp)
            {
                case Op.Debugger:
                    // An evaluation at a `debugger` statement runs it again when it ends; that ends the evaluation
                    // instead of stopping a second time.
                    if (metadata.pendingEvaluation != null)
                    {
                        FinishEvaluation(context, metadata, contextProcess);
                        return false;
                    }
                    metadata.activeBreakpoint = true;
                    if (__instance.location != null)
                    {
                        PauseAt(context, __instance.location, metadata, contextProcess, false);
                    }
                    return false;
                case Op.DebuggerNoop:
                    return false;
                case Op.DebuggerCheck:
                {
                    if (__instance.location == null)
                    {
                        return false;
                    }

                    if (metadata.pendingEvaluation != null)
                    {
                        FinishEvaluation(context, metadata, contextProcess);
                        return false;
                    }

                    List<Breakpoint> breakpoints = contextProcess.Breakpoints;
                    bool atBreakpoint =
                        breakpoints != null
                        && breakpoints.Exists(
                            (breakpoint) =>
                                breakpoint != null
                                && __instance.location.context == breakpoint.Filepath
                                && breakpoint.LineNum == __instance.location.lineNum
                        );
                    bool stepEnds =
                        metadata.stopDepth.HasValue
                        && TacContextAccessor.GetStack(context).Count <= metadata.stopDepth.Value;

                    bool breakpointOnly = atBreakpoint && !stepEnds && !metadata.activeBreakpoint;

                    if (atBreakpoint || stepEnds)
                    {
                        metadata.activeBreakpoint = true;
                    }

                    if (stepEnds)
                    {
                        metadata.stopDepth = null;
                    }

                    if (metadata.activeBreakpoint)
                    {
                        PauseAt(
                            context,
                            __instance.location,
                            metadata,
                            contextProcess,
                            breakpointOnly
                        );
                    }
                    return false;
                }
            }

            return false;
        }

        private static void FinishEvaluation(
            TAC.Context context,
            RuntimeMetadata metadata,
            ContextRegistry.ContextProcess contextProcess
        )
        {
            if (metadata.pendingEvaluation.context == context)
            {
                context.vm.pause = true;
                metadata.FinishEvaluation(contextProcess.AppController.Player);
            }
        }

        private static void PauseAt(
            TAC.Context context,
            SourceLoc location,
            RuntimeMetadata metadata,
            ContextRegistry.ContextProcess contextProcess,
            bool breakpointOnly
        )
        {
            context.vm.pause = true;
            contextProcess.PauseLine = location.lineNum;

            Message contextBreakpointRpc = ResponseFactory.CreateContextBreakpoint(
                metadata.ContextId,
                location.context,
                location.lineNum,
                metadata.GetFrames(context),
                DebugValueTree.CreateEntries(context.root.variables),
                breakpointOnly
            );

            PlayerServerEx.SendData(contextBreakpointRpc, contextProcess.AppController.Player);
        }

        [HarmonyPostfix]
        [HarmonyPatch("Evaluate")]
        static void EvaluatePostfix(TAC.Context context, CallProfiler __state)
        {
            AwaitClock.Finish(context);
            if (__state != null)
            {
                __state.FinishIntrinsic(context.lineNum < __state.IntrinsicLineNum);
            }
        }
    }

    /// <summary>
    /// Times the intrinsics that block the script thread until the game or the player responds, so program work
    /// excludes them. gh-src/Miniscript/Intrinsics.cs: <c>wait</c> blocks on <c>Task.Delay</c>;
    /// gh-src/PlayerIntrinsics.cs: <c>user_input</c> blocks in <c>GreyInterpreter.WaitInput</c>;
    /// gh-src/GuiIntrinsics.cs: <c>wait_event</c> blocks in <c>GreyInterpreter.WaitGuiEvent</c>, which games before
    /// 0.9.7442 don't have.
    /// </summary>
    public static class AwaitClock
    {
        private static int waitId = -1;
        private static int inputId = -1;
        private static int waitEventId = -1;

        [ThreadStatic]
        private static long start;

        [ThreadStatic]
        private static bool isInput;

        public static void Start(int id, TAC.Context context)
        {
            if (waitId < 0)
            {
                waitId = Intrinsic.GetByName("wait").id;
                inputId = Intrinsic.GetByName("user_input").id;
                waitEventId = Intrinsic.GetByName("wait_event")?.id ?? -1;
            }
            start =
                id == waitId || id == inputId || (waitEventId >= 0 && id == waitEventId)
                    ? System.Diagnostics.Stopwatch.GetTimestamp()
                    : 0;
            isInput = id == inputId;
            if (isInput)
            {
                (context.interpreter as Interpreter)?.SetInputWait(true);
            }
        }

        public static void Finish(TAC.Context context)
        {
            if (start == 0)
            {
                return;
            }
            long ticks = System.Diagnostics.Stopwatch.GetTimestamp() - start;
            start = 0;
            var interpreter = context.interpreter as Interpreter;
            interpreter?.AddAwaitTicks(ticks);
            if (isInput)
            {
                isInput = false;
                interpreter?.SetInputWait(false);
            }
        }
    }

    public static class TacContextAccessor
    {
        private static readonly ConditionalWeakTable<TAC.Context, object> forks =
            new ConditionalWeakTable<TAC.Context, object>();

        public static bool IsFork(TAC.Context context)
        {
            return forks.TryGetValue(context, out _);
        }

        public static TAC.Context ForkWithNewCode(TAC.Context context, List<TAC.Line> code)
        {
            TAC.Context newContext = new TAC.Context(code);
            forks.Add(newContext, null);

            if (context.variables == null)
            {
                context.variables = new ValMap();
            }
            newContext.variables = context.variables;
            newContext.outerVars = context.outerVars;
            newContext.self = context.self;
            newContext.args = context.args;
            newContext.parent = context.parent;
            newContext.resultStorage = null;
            newContext.vm = context.vm;
            newContext.partialResult = null;
            newContext.implicitResultCounter = 0;

            SetTemps(newContext, GetTemps(context));

            return newContext;
        }

        public static bool InjectCode(TAC.Context context, string source)
        {
            try
            {
                RuntimeMetadata metadata = RuntimeMetadataRegistry.GetMetadata(context);
                Parser parser = new Parser(false, metadata.tempNumOffset);
                parser.Parse(source);
                metadata.tempNumOffset = parser.GetCurrentTempNum();
                List<TAC.Line> code = parser.GetCode();

                TAC.Context newContext = ForkWithNewCode(context, code);
                GetStack(context).Push(newContext);
                return true;
            }
            catch (Exception ex)
            {
                Logger.LogError("Injection failed - " + ex.Message);
            }

            return false;
        }

        public static Stack<TAC.Context> GetStack(TAC.Context context)
        {
            return GetStack(context.vm);
        }

        public static Stack<TAC.Context> GetStack(TAC.Machine machine)
        {
            return RelevantGameMemberTable.MachineStack.GetValue(machine) as Stack<TAC.Context>;
        }

        /// <summary>
        /// <c>TAC.Machine.Step</c> advances <c>lineNum</c> before it runs a line, so a failing frame and a caller
        /// waiting on its call are one line past it. A frame that ran no line yet is at its first line.
        /// </summary>
        public static SourceLoc GetExecutionLocation(TAC.Context context)
        {
            if (context.code.Count == 0)
            {
                return null;
            }
            int line = Math.Min(Math.Max(context.lineNum - 1, 0), context.code.Count - 1);
            return context.code[line].location;
        }

        public static List<Value> GetTemps(TAC.Context context)
        {
            return RelevantGameMemberTable.ContextTemps.GetValue(context) as List<Value>;
        }

        public static void SetTemps(TAC.Context context, List<Value> values)
        {
            RelevantGameMemberTable.ContextTemps.SetValue(context, values);
        }

        public static void DumpTemps(string prefix, TAC.Context context)
        {
            List<Value> temps = GetTemps(context);

            if (temps == null)
            {
                Logger.Log(prefix + " - temps - Failed to get temps");
                return;
            }

            Dictionary<int, string> renderedTemps = new Dictionary<int, string>();

            for (var i = 0; i < temps.Count; i++)
            {
                var item = temps[i];
                if (item == null)
                    continue;
                renderedTemps[i] = item.ToString();
            }

            Logger.Log(prefix + " - temps - " + JsonConvert.SerializeObject(renderedTemps));
        }
    }

    [HarmonyPatch(typeof(TAC.Context))]
    public static class MiniscriptTacContextPatch
    {
        [HarmonyPrefix]
        [HarmonyPatch("GetSourceLoc")]
        static bool GetSourceLocPrefix(TAC.Context __instance, ref SourceLoc __result)
        {
            if (__instance.code.Count == 0)
            {
                __result = null;
                return false;
            }
            if (__instance.lineNum < 0)
            {
                __result = __instance.code[0].location;
                return false;
            }
            if (__instance.lineNum >= __instance.code.Count)
            {
                __result = __instance.code[__instance.code.Count - 1].location;
                return false;
            }
            __result = __instance.code[__instance.lineNum].location;
            return false;
        }
    }
}
