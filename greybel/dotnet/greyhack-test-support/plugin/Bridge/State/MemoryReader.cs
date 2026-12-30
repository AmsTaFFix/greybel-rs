using System;
using System.Diagnostics;
using GreyHackTestSupport.Protocol.Provider;
using UnityEngine.Profiling;

namespace GreyHackTestSupport.Plugin.Bridge.State;

internal static class MemoryReader
{
    public static Reply Read()
    {
        long heap = GC.GetTotalMemory(true);
        using Process process = Process.GetCurrentProcess();
        return new Reply.Memory(
            new MemoryReply(
                (ulong)Math.Max(0, Profiler.GetTotalAllocatedMemoryLong()),
                (ulong)Math.Max(0, Profiler.GetTotalReservedMemoryLong()),
                (ulong)Math.Max(0, heap),
                (ulong)Math.Max(0, process.WorkingSet64)
            )
        );
    }
}
