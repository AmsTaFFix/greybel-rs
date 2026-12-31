using System;
using TMPro;
using UI.Dialogs;
using UnityEngine;
using UnityEngine.UI;

namespace GreyHackMessageHook
{
    /// <summary>Uses the game's window prefabs and animations without creating a game process or consuming RAM.</summary>
    public sealed class HookWindow
    {
        public const string NamePrefix = "GreybelWindow:";
        public const string CloseName = "Close";
        public const string CollapseName = "Collapse";
        private const float ContentSpacing = 6f;

        private readonly GameObject owner;
        private readonly RectTransform root;
        private readonly RectTransform viewport;
        private readonly RectTransform content;
        private readonly Text title;
        private readonly HookWindowFrame frame;
        private readonly CanvasGroup group;
        private readonly Animator animator;
        private RectTransform buttonRow;
        private Action close;

        /// <param name="close">The title bar's close button; null closes the window.</param>
        public HookWindow(string id, string text, float width, bool canCollapse, Action close)
        {
            this.close = close;
            GameSkin skin = GameSkin.Find();
            root = HookStyle.CreateRect(
                FindDesktop(),
                NamePrefix + id,
                typeof(VerticalLayoutGroup),
                typeof(ContentSizeFitter),
                typeof(CanvasGroup),
                typeof(HookWindowFrame)
            );
            owner = root.gameObject;
            frame = owner.GetComponent<HookWindowFrame>();
            group = owner.GetComponent<CanvasGroup>();
            if (skin.Animator != null)
            {
                animator = owner.AddComponent<Animator>();
                animator.runtimeAnimatorController = skin.Animator;
                animator.updateMode = AnimatorUpdateMode.UnscaledTime;
            }
            root.anchorMin = new Vector2(0.5f, 0.5f);
            root.anchorMax = new Vector2(0.5f, 0.5f);
            root.pivot = new Vector2(0.5f, 0.5f);
            root.sizeDelta = new Vector2(width, 0f);
            HookStyle.SetColumn(owner.GetComponent<VerticalLayoutGroup>(), 0f);
            owner.GetComponent<ContentSizeFitter>().verticalFit = ContentSizeFitter
                .FitMode
                .PreferredSize;

            Image outline = HookStyle.CreateImage(root, "Outline", skin.Outline);
            outline.gameObject.AddComponent<LayoutElement>().ignoreLayout = true;
            HookStyle.Stretch(outline.rectTransform);
            outline.rectTransform.offsetMin = new Vector2(-skin.OutlineSize, -skin.OutlineSize);
            outline.rectTransform.offsetMax = new Vector2(skin.OutlineSize, skin.OutlineSize);
            ThemeBinding.Bind(outline.gameObject, theme => outline.color = theme.outline);

            Image container = HookStyle.CreateImage(root, "Container", skin.Base);
            container.raycastTarget = true;
            ThemeBinding.Bind(
                container.gameObject,
                theme => container.color = theme.window_background
            );
            HookStyle.SetColumn(container.gameObject.AddComponent<VerticalLayoutGroup>(), 0f);

            Image bar = HookStyle.CreateImage(container.transform, "Title", skin.Title);
            bar.raycastTarget = true;
            ThemeBinding.Bind(bar.gameObject, theme => bar.color = theme.title);
            var barLayout = bar.gameObject.AddComponent<LayoutElement>();
            barLayout.minHeight = skin.TitleHeight;
            barLayout.preferredHeight = skin.TitleHeight;
            bar.gameObject.AddComponent<HookWindowDrag>().Window = root;

            Image icon = HookStyle.CreateImage(bar.transform, "Icon", TrayIcon.LoadLogo());
            icon.preserveAspect = true;
            icon.color = Color.white;
            icon.rectTransform.anchorMin = new Vector2(0f, 0.5f);
            icon.rectTransform.anchorMax = new Vector2(0f, 0.5f);
            icon.rectTransform.pivot = new Vector2(0f, 0.5f);
            icon.rectTransform.anchoredPosition = skin.IconPosition;
            icon.rectTransform.sizeDelta = skin.IconSize;

            title = HookStyle.CreateLegacyText(
                bar.transform,
                "Title Text",
                skin.TitleFont,
                skin.TitleFontSize,
                TextAnchor.MiddleLeft
            );
            ThemeBinding.Bind(title.gameObject, theme => title.color = theme.titleText);
            int buttonCount = canCollapse ? 2 : 1;
            float buttonWidth =
                skin.WindowButtonInset
                + buttonCount * skin.WindowButtonSize
                + (buttonCount - 1) * skin.WindowButtonSpacing;
            HookStyle.Stretch(title.rectTransform);
            title.rectTransform.offsetMin = new Vector2(skin.TitleTextStart, skin.TitleTextInset);
            title.rectTransform.offsetMax = new Vector2(
                -(buttonWidth + skin.TitleTextInset),
                -skin.TitleTextInset
            );
            title.horizontalOverflow = HorizontalWrapMode.Overflow;
            title.text = text;
            owner.GetComponent<HookWindowFrame>().Title = title;

            if (canCollapse)
            {
                RectTransform collapse = CreateTitleButton(
                    bar.transform,
                    CollapseName,
                    1,
                    skin,
                    Toggle
                );
                Image mark = HookStyle.CreateImage(collapse, "Mark", skin.MinimizeSprite);
                mark.type = Image.Type.Sliced;
                mark.rectTransform.anchorMin = new Vector2(0.5f, 0f);
                mark.rectTransform.anchorMax = new Vector2(0.5f, 0f);
                mark.rectTransform.anchoredPosition = new Vector2(0f, skin.MinimizeHeight);
                mark.rectTransform.sizeDelta = skin.MinimizeSize;
                ThemeBinding.Bind(
                    mark.gameObject,
                    theme => mark.color = theme.title_buttons_foreground
                );
            }
            RectTransform closeButton = CreateTitleButton(
                bar.transform,
                CloseName,
                0,
                skin,
                () => Close(true)
            );
            TextMeshProUGUI glyph = HookStyle.CreateText(
                closeButton,
                "Text",
                skin.CloseFontSize,
                Color.white,
                TextAlignmentOptions.Center,
                skin.CloseFont
            );
            HookStyle.Stretch(glyph.rectTransform);
            glyph.text = skin.CloseGlyph;
            ThemeBinding.Bind(
                glyph.gameObject,
                theme => glyph.color = theme.title_buttons_foreground
            );

            Image area = HookStyle.CreateImage(container.transform, "Viewport", skin.Viewport);
            ThemeBinding.Bind(area.gameObject, theme => area.color = theme.window_background);
            viewport = area.rectTransform;
            var viewportLayout = area.gameObject.AddComponent<VerticalLayoutGroup>();
            HookStyle.SetColumn(viewportLayout, skin.ViewportSpacing);
            viewportLayout.padding = new RectOffset(
                skin.ViewportPadding.left,
                skin.ViewportPadding.right,
                skin.ViewportPadding.top,
                skin.ViewportPadding.bottom
            );
            owner.GetComponent<HookWindowFrame>().Viewport = viewport;

            content = HookStyle.CreateRect(viewport, "Content", typeof(VerticalLayoutGroup));
            HookStyle.SetColumn(content.GetComponent<VerticalLayoutGroup>(), ContentSpacing);

            root.anchoredPosition = Vector2.zero;
            root.SetAsLastSibling();
            if (animator != null)
            {
                Play(skin.ShowAnimation);
            }
        }

        public RectTransform GetContent()
        {
            return content;
        }

        public float GetContentInset()
        {
            RectOffset padding = viewport.GetComponent<VerticalLayoutGroup>().padding;
            return padding.left + padding.right;
        }

        /// <summary>The row of buttons at the bottom of the viewport, as in the game's dialogs.</summary>
        public RectTransform GetButtonRow()
        {
            if (buttonRow == null)
            {
                buttonRow = HookStyle.CreateButtonRow(viewport);
            }
            return buttonRow;
        }

        public bool IsOpen()
        {
            return owner != null && owner.activeSelf && !frame.IsCloseActive();
        }

        public bool IsCollapsed()
        {
            return viewport != null && !viewport.gameObject.activeSelf;
        }

        public void SetTitle(string text)
        {
            if (title != null)
            {
                title.text = text;
            }
        }

        public void SetPosition(Vector2 position)
        {
            root.anchoredPosition = position;
        }

        /// <summary>Called about five times a second while the window is open.</summary>
        public void SetTick(Action tick)
        {
            owner.GetComponent<HookWindowFrame>().Tick = tick;
        }

        public void SetClose(Action close)
        {
            this.close = close;
        }

        public void SetEnd(Action end)
        {
            frame.End = end;
        }

        public void Focus()
        {
            if (IsOpen())
            {
                root.SetAsLastSibling();
            }
        }

        public void Toggle()
        {
            viewport.gameObject.SetActive(!viewport.gameObject.activeSelf);
        }

        /// <summary>uDialog.Close disables input during the close animation.</summary>
        public void Close(bool isRequest = false)
        {
            if (isRequest && close != null)
            {
                close();
                return;
            }
            if (!IsOpen())
            {
                return;
            }
            frame.Tick = null;
            if (animator == null || !owner.activeInHierarchy)
            {
                HookStyle.Destroy(owner);
                return;
            }
            group.interactable = false;
            group.blocksRaycasts = false;
            Play(GameSkin.Find().CloseAnimation);
            frame.EndAfter(GameSkin.CloseSeconds);
        }

        private void Play(string animation)
        {
            animator.Play(animation);
            frame.Animation = animation;
        }

        /// <summary>The parent of the game's windows, as <c>ProgramWindow.Procesar</c> places them.</summary>
        private static Transform FindDesktop()
        {
            uDialog_TaskBar taskBar = uDialog_TaskBar.Singleton;
            if (taskBar == null)
            {
                taskBar = UnityEngine.Object.FindObjectOfType<uDialog_TaskBar>();
            }
            if (taskBar == null)
            {
                throw new InvalidOperationException("The game shows no desktop");
            }
            return taskBar.transform.parent;
        }

        /// <summary>
        /// Placed as the game's title bar buttons, <paramref name="index"/> from the right, and colored as
        /// <c>uDialog.UpdateButtonColors</c> colors them.
        /// </summary>
        private static RectTransform CreateTitleButton(
            Transform parent,
            string name,
            int index,
            GameSkin skin,
            Action press
        )
        {
            Image image = HookStyle.CreateImage(
                parent,
                HookButton.NamePrefix + name,
                skin.WindowButton
            );
            image.raycastTarget = true;
            image.color = Color.white;
            var button = image.gameObject.AddComponent<Button>();
            button.targetGraphic = image;
            button.onClick.AddListener(() => press());
            ThemeBinding.Bind(
                image.gameObject,
                theme =>
                    HookStyle.SetColors(
                        button,
                        theme.title_buttons,
                        theme.buttonsHighlight,
                        theme.buttons_background
                    )
            );
            RectTransform rect = image.rectTransform;
            rect.anchorMin = new Vector2(1f, 0.5f);
            rect.anchorMax = new Vector2(1f, 0.5f);
            rect.pivot = new Vector2(1f, 0.5f);
            rect.sizeDelta = new Vector2(skin.WindowButtonSize, skin.WindowButtonSize);
            rect.anchoredPosition = new Vector2(
                -(
                    skin.WindowButtonInset
                    + index * (skin.WindowButtonSize + skin.WindowButtonSpacing)
                ),
                0f
            );
            return rect;
        }
    }
}
