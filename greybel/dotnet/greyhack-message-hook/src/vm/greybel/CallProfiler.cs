using System;
using System.Collections.Concurrent;
using System.Collections.Generic;
using System.Diagnostics;
using System.Linq;
using System.Threading;
using GreyHackMessageHook.Payloads;
using HarmonyLib;
using Miniscript;

namespace GreyHackMessageHook.Greybel
{
    public sealed class CallProfiler
    {
        private readonly struct FunctionKey : IEquatable<FunctionKey>
        {
            public readonly string Source;
            public readonly int LineNum;
            public readonly int ColumnNum;
            public readonly string NativeName;

            public bool IsNative => NativeName != null;

            public FunctionKey(string source, int lineNum, int columnNum)
            {
                Source = source;
                LineNum = lineNum;
                ColumnNum = columnNum;
                NativeName = null;
            }

            public FunctionKey(string nativeName)
            {
                Source = null;
                LineNum = 0;
                ColumnNum = 0;
                NativeName = nativeName;
            }

            public bool Equals(FunctionKey other)
            {
                return LineNum == other.LineNum
                    && ColumnNum == other.ColumnNum
                    && NativeName == other.NativeName
                    && Source == other.Source;
            }

            public override bool Equals(object obj)
            {
                return obj is FunctionKey other && Equals(other);
            }

            public override int GetHashCode()
            {
                unchecked
                {
                    int hash = LineNum * 397 ^ ColumnNum ^ (Source?.GetHashCode() ?? 0);
                    return NativeName == null ? hash : hash ^ (NativeName.GetHashCode() * 31) ^ 1;
                }
            }
        }

        private sealed class FunctionState
        {
            public uint Active;
            public uint Calls;
            public long LastCall;
            public ulong Total;
            public ulong Self;
            public ulong Wait;
        }

        private sealed class ActiveCall
        {
            public FunctionKey Key;
            public long Start;
            public long ResumeTime;
            public bool Outermost;
        }

        private readonly Func<long> clock;
        private readonly long start;
        private readonly Dictionary<FunctionKey, FunctionState> functions =
            new Dictionary<FunctionKey, FunctionState>();
        private readonly List<ActiveCall> stack = new List<ActiveCall>();
        private long? waitStart;
        private int scriptDepth;
        private int contextCount = -1;
        private TAC.Context topContext;

        internal int IntrinsicLineNum { get; private set; }

        public LineProfiler Lines { get; }

        public CallProfiler(bool enableLineProfile = false)
            : this(GetTimeMicroseconds, enableLineProfile) { }

        public CallProfiler(Func<long> clock, bool enableLineProfile = false)
        {
            this.clock = clock;
            start = clock();
            Lines = enableLineProfile ? new LineProfiler(clock) : null;
        }

        public void PushScript(string source, int lineNum, int columnNum = 1)
        {
            Push(new FunctionKey(source, lineNum, columnNum));
        }

        public void PushNative(string name)
        {
            Push(new FunctionKey(name));
        }

        public void Pop()
        {
            PopAt(clock(), true);
        }

        public void StartWait()
        {
            StartWaitAt(clock());
        }

        public void FinishWait()
        {
            FinishWaitAt(clock());
        }

        public IReadOnlyList<ProfileEntry> GetProfile()
        {
            long now = clock();
            if (waitStart.HasValue)
            {
                FinishWaitAt(now);
            }
            while (stack.Count > 0)
            {
                PopAt(now, true);
            }

            return functions
                .OrderByDescending(pair => pair.Value.Self)
                .ThenBy(pair => pair.Key.NativeName, StringComparer.Ordinal)
                .ThenBy(pair => pair.Key.Source, StringComparer.Ordinal)
                .ThenBy(pair => pair.Key.LineNum)
                .ThenBy(pair => pair.Key.ColumnNum)
                .Select(pair => new ProfileEntry(
                    pair.Key.LineNum,
                    pair.Key.ColumnNum,
                    pair.Key.Source,
                    pair.Key.NativeName,
                    pair.Value.Calls,
                    pair.Value.Total,
                    pair.Value.Self,
                    pair.Value.Wait,
                    (ulong)Math.Max(0, pair.Value.LastCall)
                ))
                .ToArray();
        }

        /// Read the clock only when the call stack changes, charging the elapsed time to the function on top.
        internal void Step(Stack<TAC.Context> contexts)
        {
            Lines?.Step(contexts);
            if (
                contextCount == contexts.Count
                && (contextCount == 0 || ReferenceEquals(topContext, contexts.Peek()))
            )
            {
                return;
            }

            long now = clock();
            if (!waitStart.HasValue)
            {
                AddTopSelfTime(now);
            }
            UpdateContexts(contexts, now);
        }

        /// Grey Hack runs a program in time slices; the gaps between them aren't anyone's self time.
        internal void ResumeSlice()
        {
            if (waitStart.HasValue)
            {
                return;
            }
            long now = clock();
            if (stack.Count > 0)
            {
                stack[stack.Count - 1].ResumeTime = now;
            }
            Lines?.Resume(now);
        }

        internal void PauseSlice()
        {
            if (!waitStart.HasValue)
            {
                long now = clock();
                AddTopSelfTime(now);
                Lines?.Pause(now);
            }
        }

        public void StartIntrinsic(string name, int lineNum)
        {
            IntrinsicLineNum = lineNum;
            bool hasWait = waitStart.HasValue;
            if (hasWait)
            {
                FinishWait();
            }
            else
            {
                PushNative(name);
            }

            // gh-src/Miniscript/Intrinsics.cs, Intrinsics.InitIfNeeded: wait uses
            // Task.Delay(...).GetAwaiter().GetResult() and returns Intrinsic.Result.Null;
            // gh-src/PlayerIntrinsics.cs: user_input blocks in GreyInterpreter.WaitInput;
            // gh-src/GuiIntrinsics.cs: wait_event blocks in GreyInterpreter.WaitGuiEvent.
            if ((name == "wait" || name == "user_input" || name == "wait_event") && !hasWait)
            {
                StartWait();
            }
        }

        public void FinishIntrinsic(bool partial)
        {
            if (partial)
            {
                if (!waitStart.HasValue)
                {
                    StartWait();
                }
                return;
            }
            if (waitStart.HasValue)
            {
                FinishWait();
            }
            Pop();
        }

        private static long GetTimeMicroseconds()
        {
            return (long)(Stopwatch.GetTimestamp() * (1000000.0 / Stopwatch.Frequency));
        }

        private void Push(FunctionKey key)
        {
            long now = clock();
            AddTopSelfTime(now);
            PushAt(key, now);
        }

        private void PushAt(FunctionKey key, long now)
        {
            if (!functions.TryGetValue(key, out FunctionState entry))
            {
                entry = new FunctionState();
                functions.Add(key, entry);
            }

            entry.LastCall = Math.Max(0, now - start);
            bool outermost = entry.Active == 0;
            entry.Active = entry.Active == uint.MaxValue ? uint.MaxValue : entry.Active + 1;
            entry.Calls = entry.Calls == uint.MaxValue ? uint.MaxValue : entry.Calls + 1;
            stack.Add(
                new ActiveCall
                {
                    Key = key,
                    Start = now,
                    ResumeTime = now,
                    Outermost = outermost,
                }
            );
            if (!key.IsNative)
            {
                scriptDepth++;
            }
        }

        private void PopAt(long now, bool chargeSelf)
        {
            if (stack.Count == 0)
            {
                return;
            }
            if (chargeSelf)
            {
                AddTopSelfTime(now);
            }

            ActiveCall call = stack[stack.Count - 1];
            stack.RemoveAt(stack.Count - 1);
            if (!call.Key.IsNative)
            {
                scriptDepth = Math.Max(0, scriptDepth - 1);
            }
            FunctionState entry = functions[call.Key];
            entry.Active = entry.Active == 0 ? 0 : entry.Active - 1;
            if (call.Outermost)
            {
                entry.Total = Add(entry.Total, GetDuration(now, call.Start));
            }
            if (stack.Count > 0)
            {
                stack[stack.Count - 1].ResumeTime = now;
            }
        }

        private void StartWaitAt(long now)
        {
            AddTopSelfTime(now);
            Lines?.Pause(now);
            waitStart = now;
        }

        private void FinishWaitAt(long now)
        {
            if (!waitStart.HasValue)
            {
                return;
            }

            long start = waitStart.Value;
            waitStart = null;
            Lines?.Resume(now);
            ulong duration = GetDuration(now, start);
            ActiveCall native = stack.LastOrDefault(call => call.Key.IsNative);
            ActiveCall script = stack.LastOrDefault(call => !call.Key.IsNative);
            if (native != null && native == stack[stack.Count - 1])
            {
                FunctionState profile = functions[native.Key];
                profile.Wait = Add(profile.Wait, duration);
            }
            if (script != null)
            {
                FunctionState profile = functions[script.Key];
                profile.Wait = Add(profile.Wait, duration);
            }
            if (stack.Count > 0)
            {
                stack[stack.Count - 1].ResumeTime = now;
            }
        }

        private void AddTopSelfTime(long now)
        {
            if (stack.Count == 0)
            {
                return;
            }

            ActiveCall call = stack[stack.Count - 1];
            ulong duration = GetDuration(now, call.ResumeTime);
            call.ResumeTime = now;
            FunctionState profile = functions[call.Key];
            profile.Self = Add(profile.Self, duration);
        }

        private void UpdateContexts(Stack<TAC.Context> gameContexts, long now)
        {
            contextCount = gameContexts.Count;
            topContext = contextCount == 0 ? null : gameContexts.Peek();
            TAC.Context[] contexts = gameContexts.Where(context => !IsIntrinsic(context)).ToArray();
            while (scriptDepth > contexts.Length)
            {
                if (stack.Count == 0)
                {
                    scriptDepth = 0;
                    break;
                }
                if (stack[stack.Count - 1].Key.IsNative && waitStart.HasValue)
                {
                    FinishWaitAt(now);
                }
                PopAt(now, false);
            }

            if (scriptDepth == contexts.Length)
            {
                return;
            }

            for (int index = contexts.Length - scriptDepth - 1; index >= 0; index--)
            {
                TAC.Context context = contexts[index];
                SourceLoc location = context
                    .code.FirstOrDefault(line => line.location != null)
                    ?.location;
                PushAt(new FunctionKey(location?.context, location?.lineNum ?? 0, 1), now);
            }
        }

        private static bool IsIntrinsic(TAC.Context context)
        {
            return context.code.Count == 1
                && context.code[0].op == TAC.Line.Op.CallIntrinsicA
                && context.code[0].location == null;
        }

        private static ulong GetDuration(long end, long start)
        {
            return (ulong)Math.Max(0, end - start);
        }

        private static ulong Add(ulong value, ulong duration)
        {
            return ulong.MaxValue - value < duration ? ulong.MaxValue : value + duration;
        }
    }

    public static class CallProfilerRegistry
    {
        private static readonly ConcurrentDictionary<TAC.Machine, CallProfiler> Entries =
            new ConcurrentDictionary<TAC.Machine, CallProfiler>();
        private static readonly object Sync = new object();
        private static int count;
        private static int generation;

        public static bool Active => Volatile.Read(ref count) > 0;

        /// Changes on every registration change, so cached lookups know to repeat.
        public static int Generation => Volatile.Read(ref generation);

        public static void Register(TAC.Machine vm, CallProfiler profiler)
        {
            if (vm == null || profiler == null)
            {
                return;
            }

            lock (Sync)
            {
                if (!Entries.ContainsKey(vm))
                {
                    Interlocked.Increment(ref count);
                }
                Entries[vm] = profiler;
                Interlocked.Increment(ref generation);
            }
        }

        public static void Unregister(TAC.Machine vm, CallProfiler profiler)
        {
            if (vm == null)
            {
                return;
            }

            lock (Sync)
            {
                if (
                    Entries.TryGetValue(vm, out CallProfiler current)
                    && current == profiler
                    && Entries.TryRemove(vm, out _)
                )
                {
                    Interlocked.Decrement(ref count);
                    Interlocked.Increment(ref generation);
                }
            }
        }

        public static CallProfiler Get(TAC.Machine vm)
        {
            Entries.TryGetValue(vm, out CallProfiler profiler);
            return profiler;
        }
    }

    [HarmonyPatch(typeof(TAC.Machine))]
    public static class MiniscriptTacMachineProfilePatch
    {
        private static readonly AccessTools.FieldRef<TAC.Machine, Stack<TAC.Context>> StackField =
            AccessTools.FieldRefAccess<TAC.Machine, Stack<TAC.Context>>("stack");

        // Each program runs on its own thread, so the last machine and its profiler are cached per thread.
        [ThreadStatic]
        private static TAC.Machine lastMachine;

        [ThreadStatic]
        private static CallProfiler lastProfiler;

        [ThreadStatic]
        private static int lastGeneration;

        [HarmonyPrefix]
        [HarmonyPatch("Step")]
        private static void StepPrefix(TAC.Machine __instance)
        {
            if (!CallProfilerRegistry.Active)
            {
                return;
            }

            int generation = CallProfilerRegistry.Generation;
            if (!ReferenceEquals(lastMachine, __instance) || lastGeneration != generation)
            {
                lastMachine = __instance;
                lastGeneration = generation;
                lastProfiler = CallProfilerRegistry.Get(__instance);
            }

            lastProfiler?.Step(StackField(__instance));
        }
    }
}
