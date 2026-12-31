using System.Runtime.InteropServices;

namespace GreyHackTestSupport.Platform;

/// <summary>
/// Windows' CreateProcess gives a child that redirects its streams every inheritable handle of its parent, so a child
/// that outlives this process would have this process's output open, and its readers would wait for the child to end.
/// Standard input stays inheritable: a child that doesn't redirect it gets the handle as its own standard input.
/// </summary>
internal static class HandleInheritance
{
    private const uint HandleFlagInherit = 0x1;

    private static readonly int[] OutputHandleIds = [-11, -12];

    public static void DisableForOutput()
    {
        if (!OperatingSystem.IsWindows())
        {
            return;
        }
        foreach (int id in OutputHandleIds)
        {
            nint handle = GetStdHandle(id);
            if (handle != 0 && handle != -1)
            {
                SetHandleInformation(handle, HandleFlagInherit, 0);
            }
        }
    }

    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern nint GetStdHandle(int id);

    [DllImport("kernel32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool SetHandleInformation(nint handle, uint mask, uint flags);
}
