using System;
using UnityEngine;
using UnityEngine.UI;
using Object = UnityEngine.Object;

namespace GreyHackMessageHook.TerminalExtension
{
    public sealed class RegionBar : IDisposable
    {
        public const float Height = RegionLayout.BarHeightPixels;
        public const string ToggleName = "GreybelRegionToggle";

        /// <summary>Prevents the window theme from replacing the bar's sprite and colors.</summary>
        private const string IgnoreThemeTag = "IgnoreTheme";
        private const float BandTint = 0.18f;
        private const float HighlightTint = 0.32f;
        private const float ChevronWidth = 10f;
        private const float ChevronHeight = 5f;
        private const float ChevronStroke = 1.5f;
        private const float MarkerSize = 6f;
        private static readonly Vector2 MarkerPosition = new Vector2(-6f, -5f);

        private readonly GameObject owner;
        private readonly RectTransform root;
        private readonly RectTransform chevron;
        private readonly Image dot;

        public RegionBar(Transform parent, Action toggle)
        {
            root = HookStyle.CreateRect(parent, ToggleName, typeof(Image), typeof(Button));
            owner = root.gameObject;
            owner.tag = IgnoreThemeTag;
            root.sizeDelta = new Vector2(0f, Height);
            var background = owner.GetComponent<Image>();
            background.color = Color.white;
            var button = owner.GetComponent<Button>();
            button.targetGraphic = background;
            button.onClick.AddListener(() => toggle());

            chevron = HookStyle.CreateRect(root, "Chevron");
            chevron.sizeDelta = new Vector2(ChevronWidth, ChevronHeight);
            Image left = CreateStroke(chevron, "Left", -1f);
            Image right = CreateStroke(chevron, "Right", 1f);

            dot = HookStyle.CreateImage(
                root,
                "UpdateMarker",
                HookStyle.FindSprite(HookStyle.MarkerSprite)
            );
            var markerRoot = dot.rectTransform;
            markerRoot.anchorMin = Vector2.one;
            markerRoot.anchorMax = Vector2.one;
            markerRoot.pivot = Vector2.one;
            markerRoot.anchoredPosition = MarkerPosition;
            markerRoot.sizeDelta = new Vector2(MarkerSize, MarkerSize);
            dot.color = Color.red;

            ThemeBinding.Bind(
                owner,
                theme =>
                {
                    Color text = theme.terminalText;
                    HookStyle.SetColors(
                        button,
                        Tint(theme, BandTint),
                        Tint(theme, HighlightTint),
                        Tint(theme, BandTint)
                    );
                    left.color = text;
                    right.color = text;
                }
            );
        }

        public void Show(
            RegionLayout regionLayout,
            float regionHeight,
            bool isCollapsed,
            bool hasFrameUpdate
        )
        {
            if (regionLayout.IsEmpty())
            {
                owner.SetActive(false);
                return;
            }
            owner.SetActive(true);
            root.SetAsLastSibling();
            bool isTop = regionLayout.Dock == DockSide.Top;
            float edge = isTop ? 1f : 0f;
            root.anchorMin = new Vector2(0f, edge);
            root.anchorMax = new Vector2(1f, edge);
            root.pivot = new Vector2(0f, edge);
            root.anchoredPosition = new Vector2(
                0f,
                isCollapsed ? 0f
                    : isTop ? -regionHeight
                    : regionHeight
            );
            chevron.localScale = new Vector3(1f, isTop != isCollapsed ? 1f : -1f, 1f);
            dot.gameObject.SetActive(isCollapsed && hasFrameUpdate);
        }

        public void Dispose()
        {
            if (owner != null)
            {
                Object.Destroy(owner);
            }
        }

        /// <summary>Force opacity so a transparent terminal background cannot hide the bar.</summary>
        private static Color Tint(UI_Theme theme, float amount)
        {
            Color background = theme.terminalBackground;
            Color text = theme.terminalText;
            Color color = Color.Lerp(background, text, amount);
            color.a = 1f;
            return color;
        }

        private static Image CreateStroke(RectTransform chevron, string name, float side)
        {
            Image stroke = HookStyle.CreateImage(chevron, name, null);
            RectTransform rect = stroke.rectTransform;
            float halfWidth = ChevronWidth / 2f;
            float length = Mathf.Sqrt(halfWidth * halfWidth + ChevronHeight * ChevronHeight);
            rect.anchoredPosition = new Vector2(side * halfWidth / 2f, 0f);
            rect.sizeDelta = new Vector2(length + ChevronStroke / 2f, ChevronStroke);
            float angle = Mathf.Atan2(ChevronHeight, halfWidth) * Mathf.Rad2Deg;
            rect.localRotation = Quaternion.Euler(0f, 0f, -side * angle);
            return stroke;
        }
    }
}
