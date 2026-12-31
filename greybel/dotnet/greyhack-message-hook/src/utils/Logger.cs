using System.Diagnostics;

namespace GreyHackMessageHook
{
    /// <summary>Release builds remove calls and argument evaluation.</summary>
    static class Logger
    {
        private const int MessageLimit = 512;
        private const int MessageStart = 200;

        [Conditional("DEBUG")]
        public static void Log(object message)
        {
            UnityEngine.Debug.Log(message);
        }

        [Conditional("DEBUG")]
        public static void LogError(object message)
        {
            UnityEngine.Debug.LogError(message);
        }

        [Conditional("DEBUG")]
        public static void LogMessage(string prefix, string message)
        {
            UnityEngine.Debug.Log(
                message.Length <= MessageLimit
                    ? prefix + message
                    : prefix
                        + message.Substring(0, MessageStart)
                        + "... ("
                        + message.Length
                        + " characters)"
            );
        }
    }
}
