using System;
using TMPro;
using UnityEngine;
using UnityEngine.UI;
using Object = UnityEngine.Object;

namespace GreyHackMessageHook.TerminalExtension
{
    public sealed class RegionOverlay : MonoBehaviour
    {
        private SceneView view;
        private RectTransform sceneRoot;
        private RawImage image;
        private Action close;
        private Action relayout;
        private Vector2 parentSize;

        /// <param name="relayout">Handles parent size changes, which span several frames during maximize.</param>
        public static RegionOverlay Create(
            Transform parent,
            TMP_FontAsset font,
            Action close,
            Action relayout
        )
        {
            var owner = new GameObject("GreybelRegion", typeof(RectTransform), typeof(RectMask2D));
            var root = (RectTransform)owner.transform;
            root.SetParent(parent, false);
            root.localScale = Vector3.one;
            RegionOverlay overlay = owner.AddComponent<RegionOverlay>();
            overlay.close = close;
            overlay.relayout = relayout;
            overlay.view = new SceneView(font);
            var sceneOwner = new GameObject(
                "GreybelScene",
                typeof(RectTransform),
                typeof(RawImage)
            );
            overlay.sceneRoot = (RectTransform)sceneOwner.transform;
            overlay.sceneRoot.SetParent(root, false);
            overlay.sceneRoot.anchorMin = new Vector2(0f, 1f);
            overlay.sceneRoot.anchorMax = new Vector2(0f, 1f);
            overlay.sceneRoot.pivot = new Vector2(0f, 1f);
            overlay.sceneRoot.localScale = Vector3.one;
            overlay.image = sceneOwner.GetComponent<RawImage>();
            overlay.image.raycastTarget = false;
            return overlay;
        }

        public long GetRenderMicroseconds()
        {
            return view?.RenderMicroseconds ?? 0;
        }

        public void Show(RegionLayout regionLayout, float height)
        {
            var root = (RectTransform)transform;
            parentSize = ((RectTransform)root.parent).rect.size;
            float edge = regionLayout.Dock == DockSide.Top ? 1f : 0f;
            root.anchorMin = new Vector2(0f, edge);
            root.anchorMax = new Vector2(1f, edge);
            root.pivot = new Vector2(0f, edge);
            root.anchoredPosition = Vector2.zero;
            root.sizeDelta = new Vector2(0f, height);
            SceneFrame scene = regionLayout.Scene;
            image.enabled = scene != null;
            if (scene == null)
            {
                return;
            }
            sceneRoot.anchoredPosition = new Vector2((float)scene.Area.X, (float)-scene.Area.Y);
            sceneRoot.sizeDelta = new Vector2(
                scene.Area.Width * scene.Scale,
                scene.Area.Height * scene.Scale
            );
            view.Show(scene);
            image.texture = view.GetTexture();
        }

        public void Dispose()
        {
            view?.Dispose();
            view = null;
            close = null;
            relayout = null;
            Object.Destroy(gameObject);
        }

        private void LateUpdate()
        {
            if (((RectTransform)transform.parent).rect.size != parentSize)
            {
                relayout?.Invoke();
            }
            view?.RenderNextFrame();
            if (view != null)
            {
                image.texture = view.GetTexture();
            }
        }

        private void OnDestroy()
        {
            view?.Dispose();
            view = null;
            close?.Invoke();
        }
    }
}
