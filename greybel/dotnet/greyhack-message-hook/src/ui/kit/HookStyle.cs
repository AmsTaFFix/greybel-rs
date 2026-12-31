using System;
using System.Collections.Generic;
using TMPro;
using UnityEngine;
using UnityEngine.UI;
using Util;
using Object = UnityEngine.Object;

namespace GreyHackMessageHook
{
    /// <summary>The game's current theme, sprites and fonts, by the names the game's own desktop uses.</summary>
    public static class HookStyle
    {
        public const string PanelSprite = "CornerPanelRadius_0px_Fill";

        public const string MarkerSprite = "CircleBigSize_Fill";
        public const string Font = "Rubik-Regular SDF";
        public const string MediumFont = "Rubik-Medium SDF";

        /// <summary>The size of the labels of the game's file copy window.</summary>
        public const float LabelSize = 15f;

        public const string Separator = " · ";

        private static readonly Dictionary<string, Sprite> Sprites =
            new Dictionary<string, Sprite>();
        private static readonly Dictionary<string, TMP_FontAsset> Fonts =
            new Dictionary<string, TMP_FontAsset>();

        public static UI_Theme GetTheme()
        {
            return OS.GetThemeFromFile();
        }

        /// <summary>The color of text on a window's background.</summary>
        public static Color GetTextColor(UI_Theme theme)
        {
            return theme.buttons_text;
        }

        /// <summary>Null when the game has no sprite of that name.</summary>
        public static Sprite FindSprite(string name)
        {
            if (Sprites.TryGetValue(name, out Sprite entry) && entry != null)
            {
                return entry;
            }
            foreach (Sprite sprite in Resources.FindObjectsOfTypeAll<Sprite>())
            {
                if (sprite.name == name)
                {
                    Sprites[name] = sprite;
                    return sprite;
                }
            }
            return null;
        }

        /// <summary>Null when the game has no font of that name; TextMeshPro's default font applies then.</summary>
        public static TMP_FontAsset FindFont(string name)
        {
            if (Fonts.TryGetValue(name, out TMP_FontAsset entry) && entry != null)
            {
                return entry;
            }
            foreach (TMP_FontAsset font in Resources.FindObjectsOfTypeAll<TMP_FontAsset>())
            {
                if (font.name == name)
                {
                    Fonts[name] = font;
                    return font;
                }
            }
            return null;
        }

        public static RectTransform CreateRect(
            Transform parent,
            string name,
            params Type[] components
        )
        {
            var types = new Type[components.Length + 1];
            types[0] = typeof(RectTransform);
            Array.Copy(components, 0, types, 1, components.Length);
            var owner = new GameObject(name, types);
            var rect = (RectTransform)owner.transform;
            rect.SetParent(parent, false);
            rect.localScale = Vector3.one;
            return rect;
        }

        public static TextMeshProUGUI CreateText(
            Transform parent,
            string name,
            float size,
            Color color,
            TextAlignmentOptions alignment,
            TMP_FontAsset font = null
        )
        {
            RectTransform rect = CreateRect(parent, name, typeof(TextMeshProUGUI));
            var text = rect.GetComponent<TextMeshProUGUI>();
            font = font != null ? font : FindFont(Font);
            if (font != null)
            {
                text.font = font;
            }
            text.fontSize = size;
            text.color = color;
            text.alignment = alignment;
            text.raycastTarget = false;
            text.enableWordWrapping = true;
            text.richText = false;
            return text;
        }

        /// <summary>
        /// A line of a window's content in the font of the game's file copy window, colored as the theme colors
        /// the text of buttons.
        /// </summary>
        public static TextMeshProUGUI CreateLabel(Transform parent, string name)
        {
            TextMeshProUGUI text = CreateText(
                parent,
                name,
                LabelSize,
                Color.white,
                TextAlignmentOptions.MidlineLeft
            );
            ThemeBinding.Bind(text.gameObject, theme => text.color = GetTextColor(theme));
            return text;
        }

        /// <summary>A text of the game's legacy UI, as in the game's title bars and dialog buttons.</summary>
        public static Text CreateLegacyText(
            Transform parent,
            string name,
            UnityEngine.Font font,
            int size,
            TextAnchor alignment
        )
        {
            RectTransform rect = CreateRect(parent, name, typeof(Text));
            var text = rect.GetComponent<Text>();
            if (font != null)
            {
                text.font = font;
            }
            text.fontSize = size;
            text.alignment = alignment;
            text.raycastTarget = false;
            text.supportRichText = false;
            return text;
        }

        /// <summary>Sliced when the sprite has borders, as the game's window parts are.</summary>
        public static Image CreateImage(Transform parent, string name, Sprite sprite)
        {
            RectTransform rect = CreateRect(parent, name, typeof(Image));
            var image = rect.GetComponent<Image>();
            image.sprite = sprite;
            image.type =
                sprite != null && sprite.border != Vector4.zero
                    ? Image.Type.Sliced
                    : Image.Type.Simple;
            image.raycastTarget = false;
            return image;
        }

        public static void SetColumn(VerticalLayoutGroup layout, float spacing)
        {
            layout.spacing = spacing;
            layout.childControlWidth = true;
            layout.childControlHeight = true;
            layout.childForceExpandWidth = true;
            layout.childForceExpandHeight = false;
        }

        public static RectTransform CreateButtonRow(Transform parent)
        {
            RectTransform row = CreateRect(parent, "Buttons", typeof(HorizontalLayoutGroup));
            var layout = row.GetComponent<HorizontalLayoutGroup>();
            layout.childAlignment = TextAnchor.MiddleRight;
            layout.spacing = 8f;
            layout.childControlWidth = true;
            layout.childControlHeight = true;
            layout.childForceExpandWidth = false;
            layout.childForceExpandHeight = false;
            return row;
        }

        public static void Stretch(RectTransform rect)
        {
            rect.anchorMin = Vector2.zero;
            rect.anchorMax = Vector2.one;
            rect.offsetMin = Vector2.zero;
            rect.offsetMax = Vector2.zero;
        }

        public static void SetColors(Button button, Color normal, Color highlight, Color down)
        {
            ColorBlock colors = button.colors;
            colors.normalColor = normal;
            colors.highlightedColor = highlight;
            colors.selectedColor = normal;
            colors.pressedColor = down;
            colors.colorMultiplier = 1f;
            button.colors = colors;
            Navigation navigation = button.navigation;
            navigation.mode = Navigation.Mode.None;
            button.navigation = navigation;
        }

        /// <summary>Hidden at once; Unity destroys it at the end of the frame.</summary>
        public static void Destroy(GameObject owner)
        {
            if (owner != null)
            {
                owner.SetActive(false);
                Object.Destroy(owner);
            }
        }
    }
}
