using GreyHackMessageHook.Greybel;
using GreyHackMessageHook.Payloads;
using HarmonyLib;
using Miniscript;

namespace GreyHackMessageHook.Tests;

public class CallProfilerTest
{
    [Fact]
    public void ShouldProfileScriptCallsNativesRecursionAndWaits()
    {
        long now = 0;
        var profiler = new CallProfiler(() => now += 1);
        profiler.PushScript("main.src", 1);
        profiler.PushScript("main.src", 2);
        for (int index = 0; index < 3; index++)
        {
            profiler.PushScript("main.src", 3);
            profiler.PushNative("print");
            profiler.Pop();
            profiler.Pop();
        }
        profiler.Pop();

        profiler.PushScript("main.src", 4);
        for (int index = 0; index < 3; index++)
        {
            profiler.PushScript("main.src", 4);
        }
        for (int index = 0; index < 4; index++)
        {
            profiler.Pop();
        }

        profiler.PushScript("main.src", 5);
        profiler.PushNative("wait");
        profiler.StartWait();
        now += 50000;
        profiler.FinishWait();
        profiler.Pop();
        profiler.Pop();
        profiler.Pop();

        IReadOnlyList<ProfileEntry> profile = profiler.GetProfile();
        ProfileEntry column = GetScript(profile, 3);
        ProfileEntry caller = GetScript(profile, 2);
        ProfileEntry recursion = GetScript(profile, 4);
        ProfileEntry waiter = GetScript(profile, 5);
        ProfileEntry print = GetNative(profile, "print");
        ProfileEntry wait = GetNative(profile, "wait");

        Assert.Equal(3u, column.Calls);
        Assert.True(column.SelfMicroseconds > 0);
        Assert.True(column.LastCallMicroseconds > 0);
        Assert.True(waiter.LastCallMicroseconds > column.LastCallMicroseconds);
        Assert.Equal(1u, caller.Calls);
        Assert.True(caller.TotalMicroseconds >= column.TotalMicroseconds);
        Assert.True(caller.SelfMicroseconds < caller.TotalMicroseconds);
        Assert.Equal(4u, recursion.Calls);
        Assert.True(recursion.TotalMicroseconds >= recursion.SelfMicroseconds);
        Assert.True(recursion.SelfMicroseconds > 0);
        Assert.Equal(1u, waiter.Calls);
        Assert.True(waiter.WaitMicroseconds >= 50000);
        Assert.True(waiter.TotalMicroseconds >= waiter.WaitMicroseconds);
        Assert.Equal(3u, print.Calls);
        Assert.True(print.TotalMicroseconds >= print.SelfMicroseconds);
        Assert.Equal(1u, wait.Calls);
        Assert.True(wait.WaitMicroseconds >= 50000);
        Assert.True(wait.TotalMicroseconds >= wait.WaitMicroseconds);
        Assert.True(
            profile
                .Zip(profile.Skip(1))
                .All(pair => pair.First.SelfMicroseconds >= pair.Second.SelfMicroseconds)
        );
    }

    [Fact]
    public void ShouldCountUserInputAsWaiting()
    {
        long now = 0;
        var profiler = new CallProfiler(() => now += 1);
        profiler.PushScript("main.src", 1);
        profiler.StartIntrinsic("user_input", 1);
        now += 50000;
        profiler.FinishIntrinsic(false);
        profiler.Pop();

        IReadOnlyList<ProfileEntry> profile = profiler.GetProfile();
        ProfileEntry input = GetNative(profile, "user_input");
        ProfileEntry caller = GetScript(profile, 1);

        Assert.True(input.WaitMicroseconds >= 50000);
        Assert.True(input.SelfMicroseconds < 10);
        Assert.True(caller.WaitMicroseconds >= 50000);
    }

    [Fact]
    public void ShouldCountWaitEventAsWaiting()
    {
        long now = 0;
        var profiler = new CallProfiler(() => now += 1);
        profiler.PushScript("main.src", 1);
        profiler.StartIntrinsic("wait_event", 1);
        now += 50000;
        profiler.FinishIntrinsic(false);
        profiler.Pop();

        IReadOnlyList<ProfileEntry> profile = profiler.GetProfile();
        ProfileEntry waitEvent = GetNative(profile, "wait_event");

        Assert.True(waitEvent.WaitMicroseconds >= 50000);
        Assert.True(waitEvent.SelfMicroseconds < 10);
    }

    [Fact]
    public void ShouldFinishActiveProfileFramesAfterAnError()
    {
        long now = 0;
        var profiler = new CallProfiler(() => now += 1);
        profiler.PushScript("main.src", 1);
        profiler.PushScript("main.src", 2);

        ProfileEntry function = GetScript(profiler.GetProfile(), 2);

        Assert.Equal(1u, function.Calls);
        Assert.True(function.TotalMicroseconds >= function.SelfMicroseconds);
    }

    [Fact]
    public async Task ShouldStepWhileAnotherThreadUpdatesTheRegistry()
    {
        var machine = new TAC.Machine(new TAC.Context(new List<TAC.Line>()), null);
        var other = new TAC.Machine(new TAC.Context(new List<TAC.Line>()), null);
        var profiler = new CallProfiler();
        var otherProfiler = new CallProfiler();
        var harmony = new Harmony("tests.CallProfilerRegistry");
        harmony.CreateClassProcessor(typeof(MiniscriptTacMachineProfilePatch)).Patch();
        CallProfilerRegistry.Register(machine, profiler);

        try
        {
            Task writes = Task.Run(
                () =>
                {
                    for (int index = 0; index < 2000; index++)
                    {
                        CallProfilerRegistry.Register(other, otherProfiler);
                        CallProfilerRegistry.Get(machine);
                        CallProfilerRegistry.Unregister(other, otherProfiler);
                    }
                },
                TestContext.Current.CancellationToken
            );

            for (int index = 0; index < 2000; index++)
            {
                machine.Step();
            }
            await writes;

            Assert.Same(profiler, CallProfilerRegistry.Get(machine));
        }
        finally
        {
            CallProfilerRegistry.Unregister(machine, profiler);
            CallProfilerRegistry.Unregister(other, otherProfiler);
            harmony.UnpatchSelf();
        }
    }

    private static ProfileEntry GetScript(IReadOnlyList<ProfileEntry> profile, int lineNum)
    {
        return Assert.Single(
            profile,
            entry => entry.NativeName == null && entry.LineNum == lineNum
        );
    }

    private static ProfileEntry GetNative(IReadOnlyList<ProfileEntry> profile, string name)
    {
        return Assert.Single(profile, entry => entry.NativeName == name);
    }
}
