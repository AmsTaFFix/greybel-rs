namespace GreyHackMessageHook.TerminalExtension
{
    public readonly struct ModelRange
    {
        public readonly int Start;
        public readonly int Count;

        public ModelRange(int start, int count)
        {
            Start = start;
            Count = count;
        }
    }
}
