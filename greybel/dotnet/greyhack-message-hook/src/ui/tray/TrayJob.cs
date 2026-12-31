using System.Collections.Generic;

namespace GreyHackMessageHook
{
    public enum TrayJobKind
    {
        Run,
        Deploy,
    }

    public sealed class TrayJob
    {
        public TrayJob(TrayJobKind kind, string id, string name, string state, float fraction)
        {
            Kind = kind;
            Id = id;
            Name = name;
            State = state;
            Fraction = fraction;
        }

        public TrayJobKind Kind { get; }

        /// <summary>Run context id or deploy session id.</summary>
        public string Id { get; }

        public string Name { get; }

        public string State { get; }

        /// <summary>Deploy progress from 0 to 1; -1 for runs.</summary>
        public float Fraction { get; }

        public string GetLine()
        {
            return Name + HookStyle.Separator + State;
        }

        public static List<TrayJob> Create(
            IReadOnlyList<RunSummary> runs,
            IReadOnlyList<DeploySummary> deploys
        )
        {
            var jobs = new List<TrayJob>();
            foreach (RunSummary run in runs)
            {
                jobs.Add(
                    new TrayJob(TrayJobKind.Run, run.ContextId, run.ProgramName, run.StateLine, -1f)
                );
            }
            foreach (DeploySummary deploy in deploys)
            {
                jobs.Add(
                    new TrayJob(
                        TrayJobKind.Deploy,
                        deploy.SessionId,
                        deploy.Title,
                        deploy.ProgressText,
                        deploy.Fraction
                    )
                );
            }
            return jobs;
        }
    }
}
