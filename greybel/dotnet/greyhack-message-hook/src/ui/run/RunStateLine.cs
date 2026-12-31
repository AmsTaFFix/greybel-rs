using System;
using System.Globalization;

namespace GreyHackMessageHook
{
    public static class RunStateLine
    {
        /// <summary><paramref name="line"/> is the source line of a <see cref="RunPhase.Pause"/>.</summary>
        public static string Create(RunPhase phase, int line, TimeSpan elapsed)
        {
            return Describe(phase, line) + HookStyle.Separator + FormatTime(elapsed);
        }

        public static string Describe(RunPhase phase, int line)
        {
            switch (phase)
            {
                case RunPhase.InputWait:
                    return "Waiting for input";
                case RunPhase.Pause:
                    return "Paused at line " + line.ToString(CultureInfo.InvariantCulture);
                case RunPhase.End:
                    return "Ended";
                case RunPhase.Failure:
                    return "Ended with an error";
                default:
                    return "Running";
            }
        }

        /// <summary>Tenths of seconds below a minute, then minutes and seconds.</summary>
        public static string FormatTime(TimeSpan elapsed)
        {
            if (elapsed.TotalSeconds < 60)
            {
                return elapsed.TotalSeconds.ToString("0.0", CultureInfo.InvariantCulture) + " s";
            }
            int seconds = (int)elapsed.TotalSeconds;
            return (seconds / 60).ToString(CultureInfo.InvariantCulture)
                + " min "
                + (seconds % 60).ToString("00", CultureInfo.InvariantCulture)
                + " s";
        }
    }
}
