using System;
using System.Runtime.InteropServices;
using UnityEngine;

namespace GreyHackMessageHook
{
    /// <summary>macOS can wait up to a second per covered frame in <c>-[CAMetalLayer nextDrawable]</c>.</summary>
    public sealed class WindowCoverWatch : MonoBehaviour
    {
        private const string ObjectiveC = "/usr/lib/libobjc.A.dylib";

        /// <summary><c>NSApplicationOcclusionStateVisible</c>: some part of one of the application's windows shows.</summary>
        private const ulong VisibleState = 1UL << 1;

        private static WindowCoverWatch instance;
        private static bool? coverOverride;

        private IntPtr application;
        private IntPtr occlusionSelector;

        [DllImport(ObjectiveC, EntryPoint = "objc_getClass")]
        private static extern IntPtr FindClass(string name);

        [DllImport(ObjectiveC, EntryPoint = "sel_registerName")]
        private static extern IntPtr GetSelector(string name);

        [DllImport(ObjectiveC, EntryPoint = "objc_msgSend")]
        private static extern IntPtr SendForPointer(IntPtr receiver, IntPtr selector);

        [DllImport(ObjectiveC, EntryPoint = "objc_msgSend")]
        private static extern ulong SendForNumber(IntPtr receiver, IntPtr selector);

        /// <summary>Batch-mode copies have no window to cover.</summary>
        public static void Create()
        {
            if (Application.platform != RuntimePlatform.OSXPlayer || Application.isBatchMode)
            {
                return;
            }
            Attach();
        }

        /// <summary>Overrides the macOS cover state until null, including in batch mode. Unity's main thread.</summary>
        public static void Simulate(bool? isCovered)
        {
            coverOverride = isCovered;
            if (instance == null)
            {
                if (!isCovered.HasValue)
                {
                    return;
                }
                Attach();
            }
            instance.Record();
        }

        private static void Attach()
        {
            var owner = new GameObject("GreybelWindowCoverWatch");
            DontDestroyOnLoad(owner);
            instance = owner.AddComponent<WindowCoverWatch>();
        }

        private void Awake()
        {
            if (Application.platform != RuntimePlatform.OSXPlayer || Application.isBatchMode)
            {
                return;
            }
            try
            {
                application = SendForPointer(
                    FindClass("NSApplication"),
                    GetSelector("sharedApplication")
                );
                occlusionSelector = GetSelector("occlusionState");
            }
            catch (Exception error)
            {
                Logger.LogError(error);
                application = IntPtr.Zero;
            }
        }

        private void Update()
        {
            Record();
        }

        private void Record()
        {
            bool isCovered = coverOverride ?? !IsWindowVisible();
            if (isCovered == CoverTime.Game.IsCovered)
            {
                return;
            }
            CoverTime.Game.Update(isCovered);
            Logger.Log(
                isCovered
                    ? "The game's window is covered: macOS can slow its frames to about one a second"
                    : "The game's window shows"
            );
        }

        private bool IsWindowVisible()
        {
            return application == IntPtr.Zero
                || (SendForNumber(application, occlusionSelector) & VisibleState) != 0;
        }
    }
}
