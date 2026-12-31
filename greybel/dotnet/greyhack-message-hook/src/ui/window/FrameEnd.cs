using UnityEngine;
using UnityEngine.Rendering;

namespace GreyHackMessageHook
{
    /// <summary>
    /// Unity resumes <see cref="WaitForEndOfFrame"/> only on frames it renders, and on-demand rendering
    /// (<see cref="OnDemandRendering.renderFrameInterval"/> above 1) skips some.
    /// </summary>
    public static class FrameEnd
    {
        public static object Wait()
        {
            return OnDemandRendering.willCurrentFrameRender ? new WaitForEndOfFrame() : null;
        }
    }
}
