using System;
using GreyHackMessageHook.TerminalExtension;
using TMPro;
using UnityEngine;
using UnityEngine.UI;

namespace GreyHackMessageHook
{
    /// <summary>
    /// A read-only view of a windowless program's terminal: an off-screen terminal of the program's size, with its
    /// scene, drawn as frame captures draw it and scaled to the view's width. Keys never reach the program.
    /// </summary>
    public sealed class TerminalProjection : ITerminalView, IDisposable
    {
        private const float MaximumHeight = 360f;

        private readonly RawImage image;
        private readonly LayoutElement layout;
        private readonly AspectRatioFitter fitter;
        private readonly TerminalMirror mirror;
        private readonly float width;
        private RegionLayout region = RegionLayout.Empty;
        private bool hasChange = true;

        public TerminalProjection(Transform parent, Vector2Int size, float width)
        {
            this.width = width;
            RectTransform rect = HookStyle.CreateRect(
                parent,
                "Projection",
                typeof(Image),
                typeof(LayoutElement)
            );
            var background = rect.GetComponent<Image>();
            ThemeBinding.Bind(
                rect.gameObject,
                theme => background.color = theme.terminalBackground
            );
            layout = rect.GetComponent<LayoutElement>();
            RectTransform imageRect = HookStyle.CreateRect(
                rect,
                "Terminal",
                typeof(RawImage),
                typeof(AspectRatioFitter)
            );
            image = imageRect.GetComponent<RawImage>();
            image.raycastTarget = false;
            fitter = imageRect.GetComponent<AspectRatioFitter>();
            fitter.aspectMode = AspectRatioFitter.AspectMode.FitInParent;
            Fit(size.x, size.y);
            try
            {
                mirror = new TerminalMirror(Math.Max(1, size.x), Math.Max(1, size.y), false);
                ThemeBinding.Bind(
                    imageRect.gameObject,
                    theme =>
                    {
                        mirror.ApplyTheme();
                        hasChange = true;
                    }
                );
            }
            catch (InvalidOperationException error)
            {
                TextMeshProUGUI text = HookStyle.CreateLabel(rect, "Unavailable");
                text.alignment = TextAlignmentOptions.Center;
                HookStyle.Stretch(text.rectTransform);
                text.text = error.Message;
            }
        }

        public void AddText(string text, bool replace)
        {
            mirror?.AddText(text, replace);
            hasChange = true;
        }

        public void ClearScreen()
        {
            mirror?.ClearScreen();
            hasChange = true;
        }

        public void RemoveLines(int count)
        {
            mirror?.RemoveLines(count);
            hasChange = true;
        }

        public void ReplaceLine(int index, string text)
        {
            mirror?.ReplaceLine(index, text);
            hasChange = true;
        }

        public void ShowRegion(RegionLayout regionLayout)
        {
            region = regionLayout;
            mirror?.ShowRegion(regionLayout);
            hasChange = true;
        }

        public void SetScrollLock(bool lockScroll)
        {
            mirror?.SetScrollLock(lockScroll);
        }

        public void Detach() { }

        public void Draw()
        {
            if (!hasChange || mirror == null)
            {
                return;
            }
            hasChange = false;
            Texture2D texture = mirror.Draw(region);
            image.texture = texture;
            Fit(texture.width, texture.height);
        }

        public void Dispose()
        {
            mirror?.Dispose();
        }

        private void Fit(int pixelWidth, int pixelHeight)
        {
            float ratio = (float)Math.Max(1, pixelWidth) / Math.Max(1, pixelHeight);
            float height = Math.Min(MaximumHeight, width / ratio);
            layout.minHeight = height;
            layout.preferredHeight = height;
            fitter.aspectRatio = ratio;
        }
    }
}
