using System;

namespace GreyHackMessageHook.TerminalExtension
{
    public sealed class RegionLayout
    {
        /// <summary>One printed line (24) plus the list's bottom padding (10).</summary>
        public const float MinTextHeightPixels = 34f;
        public const float BarHeightPixels = 16f;

        public static readonly RegionLayout Empty = new RegionLayout(null, DockSide.Top);

        public readonly SceneFrame Scene;
        public readonly DockSide Dock;

        public RegionLayout(SceneFrame scene, DockSide dock)
        {
            Scene = scene;
            Dock = dock;
        }

        public bool IsEmpty()
        {
            return Scene == null;
        }

        public float GetRegionHeightPixels(float windowHeightPixels)
        {
            if (Scene == null)
            {
                return 0f;
            }
            float bottom = (float)Scene.Area.Y + Scene.Area.Height * Scene.Scale;
            float limit = windowHeightPixels - MinTextHeightPixels - BarHeightPixels;
            return Math.Max(0f, Math.Min(bottom, limit));
        }

        public float GetTextInsetPixels(float windowHeightPixels)
        {
            return Scene == null ? 0f : GetRegionHeightPixels(windowHeightPixels) + BarHeightPixels;
        }

        public float GetTextHeightPixels(float windowHeightPixels)
        {
            return Math.Max(0f, windowHeightPixels - GetTextInsetPixels(windowHeightPixels));
        }
    }
}
