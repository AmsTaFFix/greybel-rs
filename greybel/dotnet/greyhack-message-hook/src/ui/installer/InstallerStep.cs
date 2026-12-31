namespace GreyHackMessageHook
{
    public enum InstallerStepState
    {
        Idle,
        Active,
        Complete,
        Skip,
        Failure,
        Stop,
    }

    public sealed class InstallerStep
    {
        public InstallerStep(string label)
        {
            Label = label;
        }

        public string Label { get; }

        public InstallerStepState State { get; private set; } = InstallerStepState.Idle;

        public int Count { get; private set; }

        /// <summary>-1 while unknown or without a count.</summary>
        public int Total { get; private set; } = -1;

        public string Text { get; private set; } = "Waiting";

        public bool IsOpen()
        {
            return State == InstallerStepState.Idle || State == InstallerStepState.Active;
        }

        public float GetFraction()
        {
            switch (State)
            {
                case InstallerStepState.Complete:
                case InstallerStepState.Skip:
                    return 1f;
                case InstallerStepState.Idle:
                    return 0f;
                default:
                    return Total <= 0 ? 0f : System.Math.Min(1f, (float)Count / Total);
            }
        }

        internal void Set(InstallerStepState state, string text)
        {
            State = state;
            Text = text;
        }

        internal void SetCount(int count, int total)
        {
            Count = count;
            Total = total;
        }
    }
}
