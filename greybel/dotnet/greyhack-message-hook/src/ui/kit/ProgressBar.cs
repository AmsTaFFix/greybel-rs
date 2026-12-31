using UnityEngine;
using UnityEngine.UI;

namespace GreyHackMessageHook
{
    public sealed class ProgressBar
    {
        private readonly RectTransform fill;
        private readonly Text label;

        /// <param name="height">0 uses the file copy window's height and scales the text accordingly.</param>
        public ProgressBar(Transform parent, float height = 0f)
        {
            GameSkin skin = GameSkin.Find();
            if (height <= 0f)
            {
                height = skin.ProgressHeight;
            }
            Image frame = HookStyle.CreateImage(parent, "ProgressBar", skin.ProgressFrame);
            frame.color = skin.ProgressFrameColor;
            var layout = frame.gameObject.AddComponent<LayoutElement>();
            layout.minHeight = height;
            layout.preferredHeight = height;
            layout.flexibleWidth = 1f;
            Root = frame.rectTransform;

            Image track = HookStyle.CreateImage(frame.transform, "Track", skin.ProgressTrackSprite);
            ThemeBinding.Bind(track.gameObject, theme => track.color = theme.buttons_background);
            HookStyle.Stretch(track.rectTransform);
            track.rectTransform.offsetMin = new Vector2(skin.ProgressInset, skin.ProgressInset);
            track.rectTransform.offsetMax = new Vector2(-skin.ProgressInset, -skin.ProgressInset);

            // The game's own fill is a teal barely lighter than its track (0, 125, 134 on 0, 108, 113 in the file
            // copy window), and its sprites tint every color blue. The theme draws icon buttons in these two colors,
            // which contrast in every theme.
            Image filler = HookStyle.CreateImage(
                track.transform,
                "Fill",
                HookStyle.FindSprite(HookStyle.PanelSprite)
            );
            ThemeBinding.Bind(filler.gameObject, theme => filler.color = theme.buttons_images);
            fill = filler.rectTransform;
            HookStyle.Stretch(fill);
            fill.anchorMax = new Vector2(0f, 1f);

            label = HookStyle.CreateLegacyText(
                frame.transform,
                "ProgressText",
                skin.ProgressFont,
                Mathf.RoundToInt(skin.ProgressFontSize * height / skin.ProgressHeight),
                TextAnchor.MiddleCenter
            );
            // The file copy window's dark label is hard to read on the track, and a fill in a light theme color
            // hides light text; light text outlined in the color of the game's button text shadows reads on both.
            label.color = Color.white;
            var outline = label.gameObject.AddComponent<Outline>();
            outline.effectColor = skin.ButtonShadow;
            outline.effectDistance = skin.ButtonShadowDistance;
            HookStyle.Stretch(label.rectTransform);
        }

        public RectTransform Root { get; }

        public void Show(float fraction, string text)
        {
            fill.anchorMax = new Vector2(Mathf.Clamp01(fraction), 1f);
            fill.gameObject.SetActive(fraction > 0f);
            label.text = text;
        }
    }
}
