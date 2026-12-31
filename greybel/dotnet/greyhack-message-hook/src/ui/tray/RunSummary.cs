namespace GreyHackMessageHook
{
    public readonly struct RunSummary
    {
        public RunSummary(string contextId, string programName, string stateLine)
        {
            ContextId = contextId;
            ProgramName = programName;
            StateLine = stateLine;
        }

        public string ContextId { get; }

        public string ProgramName { get; }

        public string StateLine { get; }
    }
}
