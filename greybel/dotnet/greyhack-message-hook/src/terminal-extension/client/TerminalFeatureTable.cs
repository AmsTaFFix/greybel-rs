using System;
using System.Collections.Concurrent;

namespace GreyHackMessageHook.TerminalExtension
{
    public sealed class TerminalFeatureTable
    {
        private readonly ConcurrentDictionary<int, bool> states =
            new ConcurrentDictionary<int, bool>();
        private readonly Func<int, bool> read;

        public TerminalFeatureTable(Func<int, bool> read)
        {
            this.read = read;
        }

        public bool IsEnabled(int pid)
        {
            return states.GetOrAdd(pid, read);
        }

        public void Remove(int pid)
        {
            states.TryRemove(pid, out bool _);
        }

        public void Clear()
        {
            states.Clear();
        }
    }
}
