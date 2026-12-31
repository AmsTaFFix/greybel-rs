using System;
using System.Collections.Generic;
using HarmonyLib;
using Util;

namespace GreyHackMessageHook
{
    /// <summary>
    /// <c>ContextCreationRpc</c> arrives off the main thread, where <c>OS.IsStreamingMode</c> cannot read
    /// <c>PlayerPrefs</c>.
    /// </summary>
    [HarmonyPatch(typeof(OS))]
    public static class StreamingModeSettings
    {
        private static readonly object Lock = new object();
        private static readonly HashSet<OS.StreamingMode> ActiveModes =
            new HashSet<OS.StreamingMode>();

        /// <summary>Call on Unity's main thread.</summary>
        public static void Load()
        {
            lock (Lock)
            {
                ActiveModes.Clear();
                foreach (OS.StreamingMode mode in Enum.GetValues(typeof(OS.StreamingMode)))
                {
                    if (OS.IsStreamingMode(mode))
                    {
                        ActiveModes.Add(mode);
                    }
                }
            }
        }

        /// <summary>Names follow <c>OS.StreamingMode</c> declaration order.</summary>
        public static List<string> FindNames()
        {
            lock (Lock)
            {
                List<string> names = new List<string>();
                foreach (OS.StreamingMode mode in Enum.GetValues(typeof(OS.StreamingMode)))
                {
                    if (ActiveModes.Contains(mode))
                    {
                        names.Add(mode.ToString());
                    }
                }
                return names;
            }
        }

        [HarmonyPostfix]
        [HarmonyPatch(nameof(OS.SetStreamingMode))]
        static void SetStreamingModePostfix(OS.StreamingMode streamingMode, bool enable)
        {
            lock (Lock)
            {
                if (enable)
                {
                    ActiveModes.Add(streamingMode);
                }
                else
                {
                    ActiveModes.Remove(streamingMode);
                }
            }
        }
    }
}
