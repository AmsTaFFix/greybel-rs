namespace GreyHackMessageHook
{
    public readonly struct DeploySummary
    {
        public DeploySummary(string sessionId, string title, string progressText, float fraction)
        {
            SessionId = sessionId;
            Title = title;
            ProgressText = progressText;
            Fraction = fraction;
        }

        public string SessionId { get; }

        public string Title { get; }

        public string ProgressText { get; }

        public float Fraction { get; }
    }
}
