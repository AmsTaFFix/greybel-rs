using System;
using System.Collections.Generic;
using GreyHackMessageHook.TerminalExtension;
using TerminalPoolSystem;
using TMPro;
using UnityEngine;
using UnityEngine.Rendering;
using UnityEngine.UI;
using Util;
using Object = UnityEngine.Object;

namespace GreyHackMessageHook
{
    public sealed class TerminalMirror : IDisposable
    {
        private const float Origin = 100000f;

        /// <summary>
        /// World units between mirrors, more than the largest terminal; each mirror's camera renders all of the UI
        /// layer, so mirrors at one position draw over each other.
        /// </summary>
        private const float Spacing = 20000f;

        private static readonly HashSet<int> MirrorPositions = new HashSet<int>();

        private readonly GameObject owner;
        private readonly Camera camera;
        private readonly RenderTexture target;
        private readonly Texture2D pixels;
        private readonly TerminalListAdapter adapter;
        private readonly TerminalLineTable lines;
        private readonly bool defaultTheme;
        private readonly RectTransform region;
        private readonly RawImage regionImage;
        private SceneView sceneView;
        private bool hasScrollLock;
        private int positionIndex = -1;

        public TerminalMirror(int width, int height, bool defaultTheme)
        {
            this.defaultTheme = defaultTheme;
            if (width <= 0 || height <= 0)
            {
                throw new ArgumentException("Terminal image width and height must be positive");
            }
            if (SystemInfo.graphicsDeviceType == GraphicsDeviceType.Null)
            {
                throw new InvalidOperationException(
                    "Grey Hack has no graphics device; terminal images are unavailable"
                );
            }

            owner = new GameObject("TerminalMirror");
            positionIndex = TakePositionIndex();
            owner.transform.position = new Vector3(
                Origin + positionIndex * Spacing,
                Origin,
                Origin
            );
            Canvas canvas = CreateCanvas(owner, width, height);
            camera = CreateCamera(owner, width, height, defaultTheme);
            canvas.worldCamera = camera;
            adapter = CreateAdapter(canvas, defaultTheme);
            lines = new TerminalLineTable(adapter);
            region = CreateRegion(canvas);
            regionImage = region.GetComponent<RawImage>();
            Canvas.ForceUpdateCanvases();
            ApplyTextColor(adapter, defaultTheme);
            Canvas.ForceUpdateCanvases();

            target = new RenderTexture(width, height, 24, RenderTextureFormat.ARGB32)
            {
                antiAliasing = Math.Max(1, QualitySettings.antiAliasing),
            };
            target.Create();
            camera.targetTexture = target;
            pixels = new Texture2D(width, height, TextureFormat.RGBA32, false);
        }

        public void AddText(string text, bool replace)
        {
            int previous = adapter.Data.Count;
            double position = adapter.GetNormalizedPosition();
            adapter.AddText(text, false, false, false, -1, replace, true);
            lines.Add(text, replace, previous);
            if (hasScrollLock)
            {
                Canvas.ForceUpdateCanvases();
                adapter.SetNormalizedPosition(position);
                Canvas.ForceUpdateCanvases();
            }
            else
            {
                UpdateScroll();
            }
        }

        public void ClearScreen()
        {
            adapter.ClearScreen();
            lines.Clear();
            UpdateScroll();
        }

        public void RemoveLines(int count)
        {
            double position = adapter.GetNormalizedPosition();
            lines.Remove(count);
            UpdateAfterEdit(position);
        }

        public void ReplaceLine(int index, string text)
        {
            double position = adapter.GetNormalizedPosition();
            lines.Replace(index, text);
            UpdateAfterEdit(position);
        }

        public void SetScrollLock(bool lockScroll)
        {
            hasScrollLock = lockScroll;
        }

        /// <summary>Draws the scene when it arrives, as the player's window does, so captures and profiles see its cost.</summary>
        public void ShowRegion(RegionLayout regionLayout)
        {
            if (regionLayout.Scene == null)
            {
                return;
            }
            sceneView ??= new SceneView(adapter.GetComponentInChildren<TMP_Text>(true).font);
            sceneView.Show(regionLayout.Scene);
        }

        public byte[] Capture()
        {
            return Capture(RegionLayout.Empty);
        }

        public byte[] Capture(RegionLayout regionLayout)
        {
            return Read(regionLayout).EncodeToPNG();
        }

        public void ApplyTheme()
        {
            UI_Theme theme = GetTheme(defaultTheme);
            camera.backgroundColor = theme.terminalBackground;
            Image background = adapter.GetComponent<Image>();
            if (background != null)
            {
                background.color = theme.terminalBackground;
            }
            adapter.ApplyTheme(theme);
        }

        /// <summary>The returned texture is reused by subsequent draws.</summary>
        public Texture2D Draw(RegionLayout regionLayout)
        {
            Read(regionLayout).Apply(false, false);
            return pixels;
        }

        public void Dispose()
        {
            sceneView?.Dispose();
            sceneView = null;
            if (pixels != null)
            {
                Object.Destroy(pixels);
            }
            if (target != null)
            {
                target.Release();
                Object.Destroy(target);
            }
            if (owner != null)
            {
                Object.Destroy(owner);
            }
            if (positionIndex >= 0)
            {
                MirrorPositions.Remove(positionIndex);
                positionIndex = -1;
            }
        }

        /// <summary>Reads pixels without uploading them to the graphics card.</summary>
        private Texture2D Read(RegionLayout regionLayout)
        {
            PlaceRegion(regionLayout);
            ApplyTextColor(adapter, defaultTheme);
            Canvas.ForceUpdateCanvases();
            camera.Render();
            RenderTexture previous = RenderTexture.active;
            try
            {
                RenderTexture.active = target;
                pixels.ReadPixels(new Rect(0, 0, target.width, target.height), 0, 0);
            }
            finally
            {
                RenderTexture.active = previous;
            }
            return pixels;
        }

        private static int TakePositionIndex()
        {
            int index = 0;
            while (!MirrorPositions.Add(index))
            {
                index++;
            }
            return index;
        }

        private static Canvas CreateCanvas(GameObject owner, int width, int height)
        {
            GameObject child = new GameObject("Content", typeof(RectTransform), typeof(Canvas));
            child.transform.SetParent(owner.transform, false);
            child.SetActive(false);
            child.layer = LayerMask.NameToLayer("UI");
            RectTransform rect = (RectTransform)child.transform;
            rect.sizeDelta = new Vector2(width, height);
            rect.localScale = Vector3.one;
            Canvas canvas = child.GetComponent<Canvas>();
            canvas.renderMode = RenderMode.WorldSpace;
            return canvas;
        }

        private static Camera CreateCamera(
            GameObject owner,
            int width,
            int height,
            bool defaultTheme
        )
        {
            GameObject child = new GameObject("Camera", typeof(Camera));
            child.transform.SetParent(owner.transform, false);
            child.transform.localPosition = new Vector3(0f, 0f, -100f);
            Camera camera = child.GetComponent<Camera>();
            camera.enabled = false;
            camera.orthographic = true;
            camera.orthographicSize = height / 2f;
            camera.aspect = (float)width / height;
            camera.nearClipPlane = 0.1f;
            camera.farClipPlane = 1000f;
            camera.clearFlags = CameraClearFlags.SolidColor;
            camera.backgroundColor = GetTheme(defaultTheme).terminalBackground;
            camera.cullingMask = 1 << LayerMask.NameToLayer("UI");
            camera.useOcclusionCulling = false;
            camera.allowHDR = false;
            return camera;
        }

        private static TerminalListAdapter CreateAdapter(Canvas canvas, bool defaultTheme)
        {
            GameObject prefab = Object.FindObjectOfType<PoolPrefabs>().GetPrefab("Terminal");
            GameObject instance = Object.Instantiate(prefab, canvas.transform, false);
            instance.SetActive(false);
            TerminalListAdapter adapter = instance.GetComponentInChildren<TerminalListAdapter>(
                true
            );
            if (adapter == null)
            {
                Object.Destroy(instance);
                throw new InvalidOperationException(
                    "The Terminal prefab has no TerminalListAdapter"
                );
            }

            adapter.transform.SetParent(canvas.transform, false);
            Object.Destroy(instance);
            foreach (
                SelectableTerminal selectable in adapter.GetComponentsInChildren<SelectableTerminal>(
                    true
                )
            )
            {
                selectable.enabled = false;
            }
            RectTransform rect = (RectTransform)adapter.transform;
            rect.anchorMin = Vector2.zero;
            rect.anchorMax = Vector2.one;
            rect.offsetMin = Vector2.zero;
            rect.offsetMax = Vector2.zero;
            rect.localScale = Vector3.one;
            canvas.gameObject.SetActive(true);
            Canvas.ForceUpdateCanvases();

            UI_Theme theme = GetTheme(defaultTheme);
            Image background = adapter.GetComponent<Image>();
            if (background != null)
            {
                background.color = theme.terminalBackground;
            }
            adapter.ApplyTheme(theme);
            return adapter;
        }

        private static UI_Theme GetTheme(bool defaultTheme)
        {
            return defaultTheme ? OS.GetDefaultColorTheme() : OS.GetThemeFromFile();
        }

        private static void ApplyTextColor(TerminalListAdapter adapter, bool defaultTheme)
        {
            Color32 color = GetTheme(defaultTheme).terminalText;
            foreach (TMP_Text text in adapter.GetComponentsInChildren<TMP_Text>(true))
            {
                if (!text.overrideColorTags)
                {
                    text.color = color;
                }
            }
        }

        private void PlaceRegion(RegionLayout regionLayout)
        {
            var text = (RectTransform)adapter.transform;
            float height = regionLayout.GetRegionHeightPixels(target.height);
            SceneFrame scene = regionLayout.Scene;
            regionImage.enabled = scene != null;
            if (scene != null)
            {
                sceneView ??= new SceneView(adapter.GetComponentInChildren<TMP_Text>(true).font);
                sceneView.Show(scene);
                sceneView.RenderNextFrame();
                regionImage.texture = sceneView.GetTexture();
                float top = regionLayout.Dock == DockSide.Top ? 0f : target.height - height;
                region.anchoredPosition = new Vector2(
                    (float)scene.Area.X,
                    -(top + (float)scene.Area.Y)
                );
                region.sizeDelta = new Vector2(
                    scene.Area.Width * scene.Scale,
                    Math.Max(
                        0f,
                        Math.Min(scene.Area.Height * scene.Scale, height - (float)scene.Area.Y)
                    )
                );
                regionImage.uvRect = new Rect(
                    0f,
                    1f - region.sizeDelta.y / (scene.Area.Height * scene.Scale),
                    1f,
                    region.sizeDelta.y / (scene.Area.Height * scene.Scale)
                );
            }
            float inset = regionLayout.GetTextInsetPixels(target.height);
            Vector2 offsetMin =
                regionLayout.Dock == DockSide.Bottom ? new Vector2(0f, inset) : Vector2.zero;
            Vector2 offsetMax =
                regionLayout.Dock == DockSide.Top ? new Vector2(0f, -inset) : Vector2.zero;
            if (text.offsetMin == offsetMin && text.offsetMax == offsetMax)
            {
                return;
            }
            text.offsetMin = offsetMin;
            text.offsetMax = offsetMax;
            UpdateAfterEdit(adapter.GetNormalizedPosition());
        }

        private static RectTransform CreateRegion(Canvas canvas)
        {
            var owner = new GameObject("GreybelScene", typeof(RectTransform), typeof(RawImage));
            owner.layer = LayerMask.NameToLayer("UI");
            var rect = (RectTransform)owner.transform;
            rect.SetParent(canvas.transform, false);
            rect.anchorMin = new Vector2(0f, 1f);
            rect.anchorMax = new Vector2(0f, 1f);
            rect.pivot = new Vector2(0f, 1f);
            rect.localScale = Vector3.one;
            rect.SetAsLastSibling();
            RawImage image = owner.GetComponent<RawImage>();
            image.raycastTarget = false;
            image.enabled = false;
            return rect;
        }

        private void UpdateAfterEdit(double position)
        {
            Canvas.ForceUpdateCanvases();
            if (hasScrollLock)
            {
                adapter.SetNormalizedPosition(position);
            }
            else if (adapter.Data.Count > 0)
            {
                adapter.ScrollTo(adapter.Data.Count - 1, 1f, 1f);
            }
            Canvas.ForceUpdateCanvases();
        }

        private void UpdateScroll()
        {
            Canvas.ForceUpdateCanvases();
            if (adapter.Data.Count == 0)
            {
                return;
            }

            adapter.ScrollTo(0);
            Canvas.ForceUpdateCanvases();
            adapter.ScrollTo(adapter.Data.Count - 1, 1f, 1f);
            Canvas.ForceUpdateCanvases();
        }
    }
}
