using System;
using UnityEngine;
using UnityEngine.EventSystems;
using UnityEngine.UI;

namespace GreyHackMessageHook
{
    public sealed class HookWindowFrame : MonoBehaviour, IPointerDownHandler
    {
        private const float TickSeconds = 0.2f;

        public Action Tick;

        public Text Title;
        public RectTransform Viewport;
        public Action End;

        /// <summary>Empty before the first animation.</summary>
        public string Animation = "";
        private float nextTick;
        private float endTime = float.MaxValue;

        public bool IsCloseActive()
        {
            return endTime < float.MaxValue;
        }

        public void EndAfter(float seconds)
        {
            endTime = Time.unscaledTime + seconds;
        }

        public void OnPointerDown(PointerEventData eventData)
        {
            transform.SetAsLastSibling();
        }

        private void Update()
        {
            if (Time.unscaledTime >= endTime)
            {
                HookStyle.Destroy(gameObject);
                return;
            }
            if (Tick == null || Time.unscaledTime < nextTick)
            {
                return;
            }
            nextTick = Time.unscaledTime + TickSeconds;
            try
            {
                Tick();
            }
            catch (Exception error)
            {
                Logger.LogError("A Greybel window failed to update: " + error);
                Tick = null;
            }
        }

        private void OnDestroy()
        {
            Action end = End;
            End = null;
            try
            {
                end?.Invoke();
            }
            catch (Exception error)
            {
                Logger.LogError("A Greybel window failed to end: " + error);
            }
        }
    }
}
