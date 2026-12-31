using System;
using System.Globalization;
using System.IO;
using TMPro;
using UnityEngine;
using UnityEngine.UI;

namespace GreyHackMessageHook
{
    /// <summary>
    /// Greybel's icon in the tray of the desktop's top bar, after the chat icon, laid out and marked as the chat icon
    /// is: the tray's layout group sizes neither, so the icon takes the chat icon's size, and the count badge is the
    /// chat icon's round marker with the count on it.
    /// </summary>
    public sealed class TrayIcon : MonoBehaviour
    {
        public const string Name = "GreybelTray";
        private const string LogoResource = "GreyHackMessageHook.greybel.png";

        /// <summary>The chat icon's round marker, inactive until a chat message arrives.</summary>
        private const string ChatMarker = "Image";

        private static Sprite logo;

        private GameObject badge;
        private TextMeshProUGUI count;
        private int currentCount = -1;

        public static TrayIcon Create(IconBarChat chat)
        {
            Transform tray = chat.transform.parent;
            var chatRect = (RectTransform)chat.transform;
            var owner = new GameObject(
                Name,
                typeof(RectTransform),
                typeof(Image),
                typeof(Button),
                typeof(LayoutElement)
            );
            var rect = (RectTransform)owner.transform;
            rect.SetParent(tray, false);
            rect.SetSiblingIndex(chat.transform.GetSiblingIndex() + 1);
            rect.localScale = Vector3.one;
            rect.sizeDelta = chatRect.sizeDelta;

            var image = owner.GetComponent<Image>();
            image.sprite = LoadLogo();
            image.preserveAspect = true;
            var button = owner.GetComponent<Button>();
            button.targetGraphic = image;
            Button chatButton = chat.GetComponent<Button>();
            if (chatButton != null)
            {
                button.colors = chatButton.colors;
            }
            Navigation navigation = button.navigation;
            navigation.mode = Navigation.Mode.None;
            button.navigation = navigation;

            LayoutElement chatLayout = chat.GetComponent<LayoutElement>();
            var layout = owner.GetComponent<LayoutElement>();
            if (chatLayout != null)
            {
                layout.preferredWidth = chatLayout.preferredWidth;
                layout.preferredHeight = chatLayout.preferredHeight;
            }

            TrayIcon icon = owner.AddComponent<TrayIcon>();
            icon.CreateBadge(chat);
            button.onClick.AddListener(HookDesktop.TogglePanel);
            return icon;
        }

        public RectTransform GetRect()
        {
            return (RectTransform)transform;
        }

        private void Update()
        {
            ShowCount(HookDesktop.GetActivityCount());
        }

        private void ShowCount(int value)
        {
            if (value == currentCount)
            {
                return;
            }
            currentCount = value;
            badge.SetActive(value > 0);
            count.text = value > 99 ? "99+" : value.ToString(CultureInfo.InvariantCulture);
        }

        private void CreateBadge(IconBarChat chat)
        {
            Transform marker = chat.transform.Find(ChatMarker);
            var markerRect = marker as RectTransform;
            var markerImage = marker == null ? null : marker.GetComponent<Image>();
            RectTransform rect = HookStyle.CreateRect(transform, "Badge", typeof(Image));
            badge = rect.gameObject;
            var image = badge.GetComponent<Image>();
            image.raycastTarget = false;
            if (markerRect != null && markerImage != null)
            {
                rect.anchorMin = markerRect.anchorMin;
                rect.anchorMax = markerRect.anchorMax;
                rect.pivot = markerRect.pivot;
                rect.anchoredPosition = markerRect.anchoredPosition;
                rect.sizeDelta = markerRect.sizeDelta;
                image.sprite = markerImage.sprite;
                image.color = markerImage.color;
            }
            else
            {
                rect.anchorMin = new Vector2(1f, 0f);
                rect.anchorMax = new Vector2(1f, 0f);
                rect.sizeDelta = new Vector2(16f, 16f);
                image.sprite = HookStyle.FindSprite(HookStyle.MarkerSprite);
                image.color = HookStyle.GetTheme().buttons_images;
            }

            count = HookStyle.CreateText(
                rect,
                "Count",
                11f,
                Color.white,
                TextAlignmentOptions.Center,
                HookStyle.FindFont(HookStyle.MediumFont)
            );
            HookStyle.Stretch(count.rectTransform);
            count.enableWordWrapping = false;
            badge.SetActive(false);
        }

        public static Sprite LoadLogo()
        {
            if (logo != null)
            {
                return logo;
            }
            using Stream stream = typeof(TrayIcon).Assembly.GetManifestResourceStream(LogoResource);
            if (stream == null)
            {
                return HookStyle.FindSprite(HookStyle.MarkerSprite);
            }
            using var bytes = new MemoryStream();
            stream.CopyTo(bytes);
            var texture = new Texture2D(2, 2, TextureFormat.RGBA32, false);
            texture.LoadImage(bytes.ToArray());
            texture.filterMode = FilterMode.Bilinear;
            logo = Sprite.Create(
                texture,
                new Rect(0f, 0f, texture.width, texture.height),
                new Vector2(0.5f, 0.5f)
            );
            return logo;
        }
    }
}
