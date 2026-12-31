namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// Sends after <see cref="QuietMilliseconds"/> without another change, or <see cref="LimitMilliseconds"/>
    /// after the first change, whichever comes first.
    /// </summary>
    public sealed class SnapshotDebounce
    {
        public const uint QuietMilliseconds = 20;
        public const uint LimitMilliseconds = 100;

        private uint changeCount;
        private TerminalState? state;
        private uint? firstChange;
        private uint lastChange;

        public bool IsDue(uint changeCount, TerminalState state, bool hasPush, uint time)
        {
            if (changeCount != this.changeCount || !this.state.Equals(state))
            {
                this.changeCount = changeCount;
                this.state = state;
                lastChange = time;
                firstChange ??= time;
            }
            if (!hasPush)
            {
                firstChange = null;
                return false;
            }
            firstChange ??= time;
            return unchecked(time - lastChange) >= QuietMilliseconds
                || unchecked(time - firstChange.Value) >= LimitMilliseconds;
        }

        public void Reset()
        {
            firstChange = null;
        }
    }
}
