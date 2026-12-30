using System;
using System.Collections.Generic;
using System.Globalization;
using GreyHackMessageHook.Protocol.Provider;
using TMPro;
using UnityEngine;
using UnityEngine.EventSystems;
using UnityEngine.UI;
using Vector2 = UnityEngine.Vector2;

namespace GreyHackMessageHook
{
    public sealed class TrayPanel
        : MonoBehaviour,
            IPointerEnterHandler,
            IPointerExitHandler,
            IPointerClickHandler
    {
        public const string Name = "GreybelPanel";
        public const string JobPrefix = "GreybelJob:";
        public const string JobName = "Name";
        public const string JobState = "State";
        private const float TickSeconds = 0.2f;
        private const float DetailHeight = 26f;
        private const float BarHeight = 3f;
        private const float MinimumWidth = 380f;
        private const float TextGap = 8f;
        private const float ScreenMargin = 8f;

        private readonly List<TextMeshProUGUI> details = new List<TextMeshProUGUI>();
        private readonly List<string> jobIds = new List<string>();
        private readonly List<TrayRow> rows = new List<TrayRow>();
        private readonly List<TrayRow> jobRows = new List<TrayRow>();
        private RectTransform tray;
        private RectTransform jobRoot;
        private GameSkin skin;
        private bool hasFocus;
        private float nextTick;

        /// <summary>Only grows while open so state changes do not shift the panel's left edge.</summary>
        private float width;

        public static TrayPanel Create(RectTransform tray)
        {
            GameSkin skin = GameSkin.Find();
            Image background = HookStyle.CreateImage(tray, Name, skin.PanelSprite);
            background.raycastTarget = true;
            GameObject owner = background.gameObject;
            ThemeBinding.Bind(owner, theme => background.color = theme.contextualBackground);
            var layout = owner.AddComponent<VerticalLayoutGroup>();
            HookStyle.SetColumn(layout, 0f);
            layout.padding = new RectOffset(
                skin.PanelPadding.left,
                skin.PanelPadding.right,
                skin.PanelPadding.top,
                skin.PanelPadding.bottom
            );
            owner.AddComponent<ContentSizeFitter>().verticalFit = ContentSizeFitter
                .FitMode
                .PreferredSize;
            RectTransform root = background.rectTransform;
            root.anchorMin = Vector2.one;
            root.anchorMax = Vector2.one;
            root.pivot = skin.PanelPivot;

            TrayPanel panel = owner.AddComponent<TrayPanel>();
            panel.tray = tray;
            panel.skin = skin;
            panel.Build();
            panel.Refresh();
            return panel;
        }

        public bool IsOpen()
        {
            return this != null && gameObject.activeSelf;
        }

        public void Close()
        {
            if (this != null)
            {
                HookStyle.Destroy(gameObject);
            }
        }

        public void OnPointerEnter(PointerEventData eventData)
        {
            hasFocus = true;
        }

        public void OnPointerExit(PointerEventData eventData)
        {
            hasFocus = false;
        }

        /// <summary>Prevents clicks from reaching the parent tray icon button.</summary>
        public void OnPointerClick(PointerEventData eventData) { }

        private void Update()
        {
            if (
                Input.GetMouseButtonUp(0)
                && !hasFocus
                && !RectTransformUtility.RectangleContainsScreenPoint(
                    tray,
                    Input.mousePosition,
                    FindCamera()
                )
            )
            {
                Close();
                return;
            }
            if (Time.unscaledTime >= nextTick)
            {
                Refresh();
            }
        }

        private Camera FindCamera()
        {
            Canvas canvas = tray.GetComponentInParent<Canvas>().rootCanvas;
            return canvas.renderMode == RenderMode.ScreenSpaceOverlay ? null : canvas.worldCamera;
        }

        private void Build()
        {
            Transform root = transform;
            TrayRow header = CreateHeader(root, "Greybel message hook");
            TextMeshProUGUI version = CreateText(
                header.Left.transform.parent,
                "Version",
                skin.PanelStateFont,
                skin.PanelStateFontSize,
                TextAlignmentOptions.MidlineRight
            );
            version.text = PluginInfo.PLUGIN_VERSION;
            header.SetRight(version);
            int count = Describe().Length;
            for (int index = 0; index < count; index++)
            {
                RectTransform row = CreateRow(root, "Detail", DetailHeight);
                TextMeshProUGUI line = CreateText(
                    row,
                    "Text",
                    skin.PanelEntryFont,
                    skin.PanelEntryFontSize,
                    TextAlignmentOptions.MidlineLeft
                );
                details.Add(line);
                rows.Add(new TrayRow(row, DetailHeight, line));
            }
            CreateHeader(root, "Ongoing jobs");
            jobRoot = HookStyle.CreateRect(root, "Jobs", typeof(VerticalLayoutGroup));
            HookStyle.SetColumn(jobRoot.GetComponent<VerticalLayoutGroup>(), 0f);
        }

        private void Refresh()
        {
            nextTick = Time.unscaledTime + TickSeconds;
            string[] lines = Describe();
            for (int index = 0; index < details.Count; index++)
            {
                details[index].text = lines[index];
            }
            List<TrayJob> jobs = HookDesktop.GetJobs();
            var ids = new List<string>();
            foreach (TrayJob job in jobs)
            {
                ids.Add(job.Id);
            }
            if (!IsSame(ids, jobIds) || jobRoot.childCount == 0)
            {
                foreach (Transform child in jobRoot)
                {
                    HookStyle.Destroy(child.gameObject);
                }
                jobIds.Clear();
                jobIds.AddRange(ids);
                jobRows.Clear();
                foreach (TrayJob job in jobs)
                {
                    CreateJob(job);
                }
                if (jobs.Count == 0)
                {
                    RectTransform row = CreateRow(jobRoot, "Empty", skin.PanelEntryHeight);
                    TextMeshProUGUI empty = CreateText(
                        row,
                        "Text",
                        skin.PanelEntryFont,
                        skin.PanelEntryFontSize,
                        TextAlignmentOptions.MidlineLeft
                    );
                    empty.text = "No ongoing jobs";
                    jobRows.Add(new TrayRow(row, skin.PanelEntryHeight, empty));
                    ThemeBinding.Bind(
                        empty.gameObject,
                        theme =>
                        {
                            Color32 color = theme.contextualText;
                            color.a = GameSkin.MenuInactiveAlpha;
                            empty.color = color;
                        }
                    );
                }
            }
            else
            {
                for (int index = 0; index < jobs.Count; index++)
                {
                    Show(jobRoot.GetChild(index), jobs[index]);
                }
            }
            Fit();
        }

        private void CreateJob(TrayJob job)
        {
            Image image = HookStyle.CreateImage(jobRoot, JobPrefix + job.Id, skin.PanelSprite);
            image.raycastTarget = true;
            image.color = Color.white;
            var layout = image.gameObject.AddComponent<LayoutElement>();
            layout.minHeight = skin.PanelEntryHeight;
            layout.preferredHeight = skin.PanelEntryHeight;
            var button = image.gameObject.AddComponent<Button>();
            button.targetGraphic = image;
            TrayJobKind kind = job.Kind;
            string id = job.Id;
            button.onClick.AddListener(() =>
            {
                Close();
                HookDesktop.OpenJob(kind, id);
            });
            ThemeBinding.Bind(
                image.gameObject,
                theme =>
                {
                    HookStyle.SetColors(
                        button,
                        Color.clear,
                        theme.contextualHighlight,
                        theme.contextualBackground
                    );
                }
            );

            TextMeshProUGUI name = CreateText(
                image.transform,
                JobName,
                skin.PanelEntryFont,
                skin.PanelEntryFontSize,
                TextAlignmentOptions.MidlineLeft
            );
            TextMeshProUGUI state = CreateText(
                image.transform,
                JobState,
                skin.PanelStateFont,
                skin.PanelStateFontSize,
                TextAlignmentOptions.MidlineRight
            );
            var row = new TrayRow(image.rectTransform, skin.PanelEntryHeight, name);
            row.SetRight(state);
            jobRows.Add(row);

            if (job.Fraction >= 0f)
            {
                Image track = HookStyle.CreateImage(
                    image.transform,
                    "Track",
                    HookStyle.FindSprite(HookStyle.PanelSprite)
                );
                RectTransform trackRect = track.rectTransform;
                trackRect.anchorMin = Vector2.zero;
                trackRect.anchorMax = new Vector2(1f, 0f);
                trackRect.pivot = new Vector2(0.5f, 0f);
                trackRect.offsetMin = new Vector2(skin.PanelTextInset, 2f);
                trackRect.offsetMax = new Vector2(-skin.PanelTextInset, 2f + BarHeight);
                ThemeBinding.Bind(
                    track.gameObject,
                    theme => track.color = theme.buttons_background
                );
                Image fill = HookStyle.CreateImage(
                    trackRect,
                    "Fill",
                    HookStyle.FindSprite(HookStyle.PanelSprite)
                );
                HookStyle.Stretch(fill.rectTransform);
                ThemeBinding.Bind(fill.gameObject, theme => fill.color = theme.buttons_images);
            }
            Show(image.transform, job);
        }

        private static void Show(Transform row, TrayJob job)
        {
            row.Find(JobName).GetComponent<TMP_Text>().text = job.Name;
            row.Find(JobState).GetComponent<TMP_Text>().text = job.State;
            if (row.Find("Track/Fill") is RectTransform fill)
            {
                fill.anchorMax = new Vector2(Mathf.Clamp01(job.Fraction), 1f);
            }
        }

        private TrayRow CreateHeader(Transform parent, string text)
        {
            RectTransform row = CreateRow(parent, "Header", skin.PanelHeaderHeight);
            Image line = HookStyle.CreateImage(row, "Separator", skin.PanelSeparatorSprite);
            line.color = skin.PanelSeparatorColor;
            RectTransform lineRect = line.rectTransform;
            lineRect.anchorMin = Vector2.zero;
            lineRect.anchorMax = new Vector2(1f, 0f);
            lineRect.pivot = new Vector2(0.5f, 0f);
            lineRect.sizeDelta = new Vector2(0f, skin.PanelSeparatorHeight);
            TextMeshProUGUI label = CreateText(
                row,
                "Text",
                skin.PanelHeaderFont,
                skin.PanelHeaderFontSize,
                TextAlignmentOptions.MidlineLeft
            );
            label.text = text;
            var header = new TrayRow(row, skin.PanelHeaderHeight, label);
            rows.Add(header);
            return header;
        }

        private static RectTransform CreateRow(Transform parent, string name, float height)
        {
            RectTransform row = HookStyle.CreateRect(parent, name, typeof(LayoutElement));
            var layout = row.GetComponent<LayoutElement>();
            layout.minHeight = height;
            layout.preferredHeight = height;
            return row;
        }

        private TextMeshProUGUI CreateText(
            Transform parent,
            string name,
            TMP_FontAsset font,
            float size,
            TextAlignmentOptions alignment
        )
        {
            TextMeshProUGUI text = HookStyle.CreateText(
                parent,
                name,
                size,
                Color.white,
                alignment,
                font
            );
            HookStyle.Stretch(text.rectTransform);
            text.margin = new Vector4(skin.PanelTextInset, 0f, skin.PanelTextInset, 0f);
            text.enableWordWrapping = false;
            text.overflowMode = TextOverflowModes.Ellipsis;
            ThemeBinding.Bind(text.gameObject, theme => text.color = theme.contextualText);
            return text;
        }

        private void Fit()
        {
            float widest = Mathf.Max(skin.PanelWidth, MinimumWidth);
            foreach (TrayRow row in GetRows())
            {
                widest = Mathf.Max(widest, row.Measure());
            }
            width = Mathf.Min(Mathf.Max(width, Mathf.Ceil(widest)), GetMaxWidth());
            var root = (RectTransform)transform;
            root.sizeDelta = new Vector2(width, 0f);
            root.anchoredPosition =
                skin.PanelPosition
                + new Vector2((skin.PanelWidth - width) * (1f - skin.PanelPivot.x), 0f);
            foreach (TrayRow row in GetRows())
            {
                row.Fit(width);
            }
        }

        private IEnumerable<TrayRow> GetRows()
        {
            foreach (TrayRow row in rows)
            {
                yield return row;
            }
            foreach (TrayRow row in jobRows)
            {
                yield return row;
            }
        }

        private float GetMaxWidth()
        {
            var corners = new Vector3[4];
            (
                (RectTransform)tray.GetComponentInParent<Canvas>().rootCanvas.transform
            ).GetWorldCorners(corners);
            float left = corners[0].x;
            ((RectTransform)transform).GetWorldCorners(corners);
            return (corners[2].x - left) / transform.lossyScale.x - ScreenMargin;
        }

        private static bool IsSame(List<string> first, List<string> second)
        {
            if (first.Count != second.Count)
            {
                return false;
            }
            for (int index = 0; index < first.Count; index++)
            {
                if (first[index] != second[index])
                {
                    return false;
                }
            }
            return true;
        }

        private static string[] Describe()
        {
            Typeport.Duplex.VersionNumber version = GreyHack.Definition.Version;
            return new[]
            {
                "Grey Hack " + GameVersion.Current + HookStyle.Separator + DescribeMode(),
                "Protocol greyhack "
                    + version.Major.ToString(CultureInfo.InvariantCulture)
                    + "."
                    + version.Minor.ToString(CultureInfo.InvariantCulture),
                "Listening on "
                    + Proxy.GetEndpoint()
                    + HookStyle.Separator
                    + FormatCount(Proxy.GetConnectionCount(), "connection", "connections"),
                "Features: " + DescribeFeatures(),
            };
        }

        private static string DescribeMode()
        {
            switch (ServerAccess.ReadMode())
            {
                case GameMode.SinglePlayer:
                    return "single-player";
                case GameMode.Multiplayer:
                    return "multiplayer";
                default:
                    return "no game";
            }
        }

        private static string DescribeFeatures()
        {
            string features = Plugin.Features?.Value ?? FeatureSet.TerminalExtension;
            return features.Trim().Length == 0 ? "none" : features;
        }

        private static string FormatCount(int count, string one, string many)
        {
            return count.ToString(CultureInfo.InvariantCulture) + " " + (count == 1 ? one : many);
        }

        private sealed class TrayRow
        {
            public readonly TMP_Text Left;
            private readonly LayoutElement layout;
            private readonly float height;
            private TMP_Text right;

            public TrayRow(RectTransform row, float height, TMP_Text left)
            {
                layout = row.GetComponent<LayoutElement>();
                this.height = height;
                Left = left;
            }

            public void SetRight(TMP_Text text)
            {
                right = text;
                Vector4 margin = Left.margin;
                Left.margin = new Vector4(margin.x, margin.y, TextGap, margin.w);
                margin = right.margin;
                right.margin = new Vector4(TextGap, margin.y, margin.z, margin.w);
                RectTransform rect = right.rectTransform;
                rect.anchorMin = new Vector2(1f, 0f);
                rect.pivot = new Vector2(1f, 0.5f);
            }

            public float Measure()
            {
                return GetWidth(Left) + GetRightWidth();
            }

            public void Fit(float width)
            {
                float rightWidth = GetRightWidth();
                if (right != null)
                {
                    right.rectTransform.sizeDelta = new Vector2(rightWidth, 0f);
                    Left.rectTransform.offsetMax = new Vector2(-rightWidth, 0f);
                }
                float leftWidth = width - rightWidth;
                Vector2 line = Left.GetPreferredValues(
                    float.PositiveInfinity,
                    float.PositiveInfinity
                );
                bool isWide = line.x > leftWidth;
                Left.enableWordWrapping = isWide;
                float rowHeight = height;
                if (isWide)
                {
                    Vector4 margin = Left.margin;
                    // TMP's preferred values take the width inside the margins and add the margins to the result.
                    float wrapHeight = Left.GetPreferredValues(
                        leftWidth - margin.x - margin.z,
                        float.PositiveInfinity
                    ).y;
                    rowHeight += Mathf.Max(0f, wrapHeight - line.y);
                }
                rowHeight = Mathf.Ceil(rowHeight);
                layout.minHeight = rowHeight;
                layout.preferredHeight = rowHeight;
            }

            /// <summary>Pixel rounding prevents wrapping of the left text.</summary>
            private float GetRightWidth()
            {
                return right != null ? Mathf.Ceil(GetWidth(right)) : 0f;
            }

            private static float GetWidth(TMP_Text text)
            {
                return text.GetPreferredValues(float.PositiveInfinity, float.PositiveInfinity).x;
            }
        }
    }
}
