using System.Linq;
using TMPro;
using UI.Dialogs;
using UnityEngine;
using UnityEngine.UI;
using Object = UnityEngine.Object;

namespace GreyHackMessageHook
{
    /// <summary>Defaults come from Grey Hack 0.9.7403's Terminal, CopyWindow, ContextualMenu and NetworksUI prefabs.</summary>
    public sealed class GameSkin
    {
        /// <summary>All game windows share Terminal's dialog parts.</summary>
        private const string WindowTemplate = "Terminal";

        /// <summary>CopyWindow is the game's only window with a progress bar.</summary>
        private const string ProgressTemplate = "CopyWindow";
        private const string MenuTemplate = "ContextualMenu";
        private const string IconName = "IconWindow";
        private const string MinimizeMark = "Text";
        private const string ProgressTrack = "FillerBg";
        private const string ProgressLabel = "Label";
        private const string PanelHeader = "WifiStatus";
        private const string PanelEntry = "wifi_network";
        private const string PanelSeparator = "Separador";
        private const string PanelEntryName = "essid";
        private const string PanelEntryState = "porcentaje";

        /// <summary>OpcionContextual.SetColors uses this alpha for inactive entries.</summary>
        public const byte MenuInactiveAlpha = 130;

        private static GameSkin current;

        public Sprite Base { get; private set; } = HookStyle.FindSprite("uDialog_kOS_Base");
        public Sprite Outline { get; private set; } = HookStyle.FindSprite("uDialog_kOS_Outline");
        public Sprite Title { get; private set; } = HookStyle.FindSprite("uDialog_kOS_Title");
        public Sprite Viewport { get; private set; } = HookStyle.FindSprite("uDialog_kOS_Viewport");
        public Sprite Button { get; private set; } = HookStyle.FindSprite("uDialog_kOS_Button");

        public Sprite WindowButton { get; private set; } =
            HookStyle.FindSprite("uDialog_kOS_CloseButton");

        /// <summary>Animation states invoked by uDialog.PlayAnimation.</summary>
        public RuntimeAnimatorController Animator { get; private set; }
        public string ShowAnimation { get; private set; } = nameof(eShowAnimation.Grow);
        public string CloseAnimation { get; private set; } = nameof(eCloseAnimation.Close);

        /// <summary>uDialog.Close animations last 25 frames at 60 frames per second.</summary>
        public const float CloseSeconds = 0.5f;
        public float OutlineSize { get; private set; } = 8f;
        public float TitleHeight { get; private set; } = 35f;
        public Font TitleFont { get; private set; } = FindFont("Rubik-Regular");
        public int TitleFontSize { get; private set; } = 16;

        public float TitleTextStart { get; private set; } = 39f;

        public float TitleTextInset { get; private set; } = 8f;
        public Vector2 IconPosition { get; private set; } = new Vector2(8f, 0f);
        public Vector2 IconSize { get; private set; } = new Vector2(30f, 24f);
        public float WindowButtonSize { get; private set; } = 28f;
        public float WindowButtonSpacing { get; private set; } = 2f;

        public float WindowButtonInset { get; private set; } = 4.7f;
        public TMP_FontAsset CloseFont { get; private set; } =
            HookStyle.FindFont("LiberationSans SDF");
        public float CloseFontSize { get; private set; } = 14f;
        public string CloseGlyph { get; private set; } = "X";
        public Sprite MinimizeSprite { get; private set; } =
            HookStyle.FindSprite(HookStyle.PanelSprite);
        public Vector2 MinimizeSize { get; private set; } = new Vector2(8.5f, 1.35f);
        public float MinimizeHeight { get; private set; } = 10f;
        public RectOffset ViewportPadding { get; private set; } = new RectOffset(16, 16, 16, 16);
        public float ViewportSpacing { get; private set; } = 16f;
        public Vector2 ButtonSize { get; private set; } = new Vector2(128f, 32f);
        public Font ButtonFont { get; private set; } = FindFont("Rubik-Regular");
        public int ButtonFontSize { get; private set; } = 14;
        public Color ButtonShadow { get; private set; } = Color.black;
        public Vector2 ButtonShadowDistance { get; private set; } = new Vector2(1f, -1f);

        public float ProgressHeight { get; private set; } = 30f;
        public Sprite ProgressFrame { get; private set; } = HookStyle.FindSprite("box");
        public Color ProgressFrameColor { get; private set; } = new Color(0f, 0.788f, 0.648f);
        public Sprite ProgressTrackSprite { get; private set; } =
            HookStyle.FindSprite("metalPanel_plate_1");
        public float ProgressInset { get; private set; } = 3f;
        public Font ProgressFont { get; private set; } = FindFont("Rubik-Regular");
        public int ProgressFontSize { get; private set; } = 18;

        public Sprite MenuSprite { get; private set; } =
            HookStyle.FindSprite(HookStyle.PanelSprite);
        public float MenuWidth { get; private set; } = 180f;
        public float MenuEntryHeight { get; private set; } = 32f;
        public TMP_FontAsset MenuFont { get; private set; } = HookStyle.FindFont("Lato-Medium SDF");
        public float MenuFontSize { get; private set; } = 17.5f;

        public float MenuTextStart { get; private set; } = 20f;
        public Sprite PanelSprite { get; private set; } =
            HookStyle.FindSprite(HookStyle.PanelSprite);
        public float PanelWidth { get; private set; } = 280f;
        public Vector2 PanelPosition { get; private set; } = new Vector2(-109.5f, -28.04f);
        public Vector2 PanelPivot { get; private set; } = new Vector2(0.5f, 1f);
        public RectOffset PanelPadding { get; private set; } = new RectOffset(0, 0, 0, 0);
        public float PanelHeaderHeight { get; private set; } = 38f;
        public TMP_FontAsset PanelHeaderFont { get; private set; } =
            HookStyle.FindFont(HookStyle.Font);
        public float PanelHeaderFontSize { get; private set; } = 18f;
        public float PanelTextInset { get; private set; } = 16f;
        public Sprite PanelSeparatorSprite { get; private set; } =
            HookStyle.FindSprite(HookStyle.PanelSprite);
        public float PanelSeparatorHeight { get; private set; } = 1.5f;
        public Color PanelSeparatorColor { get; private set; } = new Color(1f, 1f, 1f, 0.3f);
        public float PanelEntryHeight { get; private set; } = 35f;
        public TMP_FontAsset PanelEntryFont { get; private set; } =
            HookStyle.FindFont(HookStyle.Font);
        public float PanelEntryFontSize { get; private set; } = 16f;
        public TMP_FontAsset PanelStateFont { get; private set; } =
            HookStyle.FindFont(HookStyle.Font);
        public float PanelStateFontSize { get; private set; } = 14f;

        /// <summary>Cache the style because game prefabs do not change during execution.</summary>
        public static GameSkin Find()
        {
            if (current == null)
            {
                current = new GameSkin();
                current.ReadWindow();
                current.ReadProgress();
                current.ReadMenu();
                current.ReadPanel();
            }
            return current;
        }

        private static Font FindFont(string name)
        {
            return Resources.FindObjectsOfTypeAll<Font>().FirstOrDefault(font => font.name == name);
        }

        private static uDialog FindWindowTemplate()
        {
            uDialog[] dialogs = Resources
                .FindObjectsOfTypeAll<uDialog>()
                .Where(dialog =>
                    dialog.GO_Container != null
                    && dialog.GO_Outline != null
                    && dialog.GO_Title != null
                    && dialog.GO_TitleText != null
                    && dialog.GO_Viewport != null
                    && dialog.GO_TitleCloseButton != null
                    && dialog.GO_TitleMinimizeButton != null
                    && dialog.GO_Container.sprite != null
                )
                .ToArray();
            // The prefab rather than an open window, which the player may have resized or maximized.
            return dialogs.FirstOrDefault(dialog =>
                    dialog.name == WindowTemplate && !dialog.gameObject.scene.IsValid()
                )
                ?? dialogs.FirstOrDefault(dialog => dialog.name == WindowTemplate)
                ?? dialogs.FirstOrDefault();
        }

        private static GameObject FindPrefab(string name)
        {
            PoolPrefabs pool = Object.FindObjectOfType<PoolPrefabs>();
            return pool == null ? null : pool.GetPrefab(name);
        }

        private void ReadWindow()
        {
            uDialog dialog = FindWindowTemplate();
            if (dialog == null)
            {
                Logger.LogError("Greybel's windows: the game has no window to take the style of");
                return;
            }
            Animator = dialog.RuntimeAnimatorController;
            ShowAnimation = dialog.ShowAnimation.ToString();
            CloseAnimation = dialog.CloseAnimation.ToString();
            Base = dialog.GO_Container.sprite;
            Outline = dialog.GO_Outline.sprite;
            OutlineSize = dialog.GO_Outline.rectTransform.offsetMax.x;
            Title = dialog.GO_Title.sprite;
            Viewport = dialog.GO_Viewport.sprite;
            LayoutElement title = dialog.GO_Title.GetComponent<LayoutElement>();
            if (title != null && title.preferredHeight > 0f)
            {
                TitleHeight = title.preferredHeight;
            }
            Text titleText = dialog.GO_TitleText;
            TitleFont = titleText.font;
            TitleFontSize = titleText.fontSize;
            TitleTextStart = titleText.rectTransform.offsetMin.x;
            TitleTextInset = titleText.rectTransform.offsetMin.y;
            if (dialog.GO_Title.transform.Find(IconName) is RectTransform icon)
            {
                IconPosition = icon.anchoredPosition;
                IconSize = icon.sizeDelta;
            }

            Image close = dialog.GO_TitleCloseButton.GetComponent<Image>();
            WindowButton = close.sprite;
            var closeRect = (RectTransform)close.transform;
            LayoutElement closeSize = close.GetComponent<LayoutElement>();
            if (closeSize != null && closeSize.preferredHeight > 0f)
            {
                WindowButtonSize = closeSize.preferredHeight;
            }
            var buttons = (RectTransform)closeRect.parent;
            WindowButtonInset = -buttons.anchoredPosition.x;
            HorizontalLayoutGroup buttonLayout = buttons.GetComponent<HorizontalLayoutGroup>();
            if (buttonLayout != null)
            {
                WindowButtonSpacing = buttonLayout.spacing;
            }
            TMP_Text glyph = dialog.GO_TitleCloseButton.GetComponentInChildren<TMP_Text>(true);
            if (glyph != null)
            {
                CloseFont = glyph.font;
                CloseFontSize = glyph.fontSize;
                CloseGlyph = glyph.text;
            }
            if (dialog.GO_TitleMinimizeButton.transform.Find(MinimizeMark) is RectTransform mark)
            {
                MinimizeSprite = mark.GetComponent<Image>().sprite;
                MinimizeSize = mark.sizeDelta;
                MinimizeHeight = mark.anchoredPosition.y;
            }

            VerticalLayoutGroup viewport = dialog.GO_Viewport.GetComponent<VerticalLayoutGroup>();
            if (viewport != null)
            {
                ViewportPadding = viewport.padding;
                ViewportSpacing = viewport.spacing;
            }
            if (dialog.GO_ButtonTemplate != null)
            {
                Image button = dialog.GO_ButtonTemplate.GetComponent<Image>();
                Button = button.sprite;
                LayoutElement size = button.GetComponent<LayoutElement>();
                if (size != null)
                {
                    ButtonSize = new Vector2(size.preferredWidth, size.preferredHeight);
                }
                Text label = button.GetComponentInChildren<Text>(true);
                if (label != null)
                {
                    ButtonFont = label.font;
                    ButtonFontSize = label.fontSize;
                    Shadow shadow = label.GetComponent<Shadow>();
                    if (shadow != null)
                    {
                        ButtonShadow = shadow.effectColor;
                        ButtonShadowDistance = shadow.effectDistance;
                    }
                }
            }
        }

        private void ReadProgress()
        {
            global::ProgressBar.ProgressBarBehaviour bar = FindPrefab(ProgressTemplate)
                ?.GetComponentInChildren<global::ProgressBar.ProgressBarBehaviour>(true);
            if (bar == null)
            {
                return;
            }
            Image frame = bar.GetComponent<Image>();
            ProgressFrame = frame.sprite;
            ProgressFrameColor = frame.color;
            ProgressHeight = ((RectTransform)bar.transform).sizeDelta.y;
            if (bar.transform.Find(ProgressTrack) is RectTransform track)
            {
                Image image = track.GetComponent<Image>();
                ProgressTrackSprite = image.sprite;
                ProgressInset = track.offsetMin.x;
            }
            Text label = bar.transform.Find(ProgressLabel)?.GetComponent<Text>();
            if (label != null)
            {
                ProgressFont = label.font;
                ProgressFontSize = label.fontSize;
            }
        }

        private void ReadMenu()
        {
            ContextualMenu menu = Resources
                .FindObjectsOfTypeAll<ContextualMenu>()
                .FirstOrDefault(candidate =>
                    candidate.name == MenuTemplate && candidate.prefabOpcionContextual != null
                );
            if (menu == null)
            {
                return;
            }
            MenuSprite = menu.GetComponent<Image>().sprite;
            MenuWidth = ((RectTransform)menu.transform).sizeDelta.x;
            GameObject entry = menu.prefabOpcionContextual;
            LayoutElement height = entry.GetComponent<LayoutElement>();
            if (height != null && height.preferredHeight > 0f)
            {
                MenuEntryHeight = height.preferredHeight;
            }
            TMP_Text text = entry.GetComponentInChildren<TMP_Text>(true);
            if (text != null)
            {
                MenuFont = text.font;
                MenuFontSize = text.fontSize;
                MenuTextStart = text.margin.x;
            }
        }

        private void ReadPanel()
        {
            NetworksUI panel = Resources
                .FindObjectsOfTypeAll<NetworksUI>()
                .OrderBy(candidate => candidate.gameObject.scene.IsValid() ? 0 : 1)
                .FirstOrDefault();
            if (panel == null)
            {
                return;
            }
            var root = (RectTransform)panel.transform;
            PanelSprite = panel.GetComponent<Image>().sprite;
            PanelWidth = root.sizeDelta.x;
            PanelPosition = root.anchoredPosition;
            PanelPivot = root.pivot;
            VerticalLayoutGroup layout = panel.GetComponent<VerticalLayoutGroup>();
            if (layout != null)
            {
                PanelPadding = layout.padding;
            }
            if (root.Find(PanelHeader) is RectTransform header)
            {
                PanelHeaderHeight = header.sizeDelta.y;
                TMP_Text text = header.GetComponentInChildren<TMP_Text>(true);
                if (text != null)
                {
                    PanelHeaderFont = text.font;
                    PanelHeaderFontSize = text.fontSize;
                    PanelTextInset = text.margin.x;
                }
                Image line = header.Find(PanelSeparator)?.GetComponent<Image>();
                if (line != null)
                {
                    PanelSeparatorSprite = line.sprite;
                    PanelSeparatorHeight = line.rectTransform.sizeDelta.y;
                    PanelSeparatorColor = line.color;
                }
            }
            if (root.Find(PanelEntry) is RectTransform entry)
            {
                PanelEntryHeight = entry.sizeDelta.y;
                TMP_Text name = entry.Find(PanelEntryName)?.GetComponent<TMP_Text>();
                if (name != null)
                {
                    PanelEntryFont = name.font;
                    PanelEntryFontSize = name.fontSize;
                }
                TMP_Text state = entry.Find(PanelEntryState)?.GetComponent<TMP_Text>();
                if (state != null)
                {
                    PanelStateFont = state.font;
                    PanelStateFontSize = state.fontSize;
                }
            }
        }
    }
}
