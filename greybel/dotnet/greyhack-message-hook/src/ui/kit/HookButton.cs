using System;
using UnityEngine;
using UnityEngine.UI;

namespace GreyHackMessageHook
{
    /// <summary>
    /// A button of the game's dialogs, colored as <c>uDialog.UpdateButtonColors</c> colors them; its object is named
    /// after its label.
    /// </summary>
    public sealed class HookButton
    {
        public const string NamePrefix = "GreybelButton:";

        private readonly Button button;
        private readonly Text label;
        private Action press;

        public HookButton(Transform parent, string text, Action press)
        {
            this.press = press;
            GameSkin skin = GameSkin.Find();
            Image background = HookStyle.CreateImage(parent, NamePrefix + text, skin.Button);
            background.raycastTarget = true;
            background.color = Color.white;
            button = background.gameObject.AddComponent<Button>();
            button.targetGraphic = background;
            button.onClick.AddListener(() => this.press?.Invoke());
            var layout = background.gameObject.AddComponent<LayoutElement>();
            layout.minWidth = skin.ButtonSize.x;
            layout.preferredWidth = skin.ButtonSize.x;
            layout.minHeight = skin.ButtonSize.y;
            layout.preferredHeight = skin.ButtonSize.y;

            label = HookStyle.CreateLegacyText(
                background.transform,
                "Text",
                skin.ButtonFont,
                skin.ButtonFontSize,
                TextAnchor.MiddleCenter
            );
            HookStyle.Stretch(label.rectTransform);
            label.text = text;
            var shadow = label.gameObject.AddComponent<Shadow>();
            shadow.effectColor = skin.ButtonShadow;
            shadow.effectDistance = skin.ButtonShadowDistance;
            ThemeBinding.Bind(
                background.gameObject,
                theme =>
                {
                    HookStyle.SetColors(
                        button,
                        theme.buttons_background,
                        theme.buttonsHighlight,
                        theme.buttons_background
                    );
                    label.color = theme.buttons_text;
                }
            );
        }

        public void Change(string text, Action press)
        {
            label.text = text;
            button.name = NamePrefix + text;
            this.press = press;
        }

        public void Press()
        {
            button.onClick.Invoke();
        }
    }
}
