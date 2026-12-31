using System;
using UnityEngine;

namespace GreyHackBrowser.GameBrowser
{
    internal static class GameCursor
    {
        /// <summary>Ultralight's <c>ULCursor</c> values the game has a cursor for.</summary>
        private const int HandCursor = 2;
        private const int TextCursor = 3;
        private const int WaitCursor = 4;
        private const int VerticalTextCursor = 30;
        private const int ProgressCursor = 34;
        private const int GrabCursor = 41;
        private const int ActiveGrabCursor = 42;

        /// <summary>Indices in <see cref="MouseCursor.hardwareCursors"/>: the game's <c>CursorID</c>.</summary>
        private const int TextIndex = 0;
        private const int HandIndex = 2;

        public static void Show(int cursor)
        {
            try
            {
                var mouseCursor = MouseCursor.Singleton;

                if (mouseCursor == null)
                    return;

                switch (cursor)
                {
                    case TextCursor:
                    case VerticalTextCursor:
                        ShowHardwareCursor(mouseCursor, TextIndex);
                        break;
                    case HandCursor:
                    case GrabCursor:
                    case ActiveGrabCursor:
                        ShowHardwareCursor(mouseCursor, HandIndex);
                        break;
                    case WaitCursor:
                    case ProgressCursor:
                        mouseCursor.SetWaitCursor();
                        break;
                    default:
                        mouseCursor.SetNormalCursor();
                        break;
                }
            }
            catch (Exception exception)
            {
                Plugin.Log.LogWarning($"The cursor was not set: {exception.Message}");
            }
        }

        /// <summary>Sprite-name lookup fails. The text cursor's hotspot is its center, the hand's its fingertip at the top left.</summary>
        private static void ShowHardwareCursor(MouseCursor mouseCursor, int index)
        {
            var cursors = mouseCursor.hardwareCursors;

            if (cursors == null || index >= cursors.Count || cursors[index] == null)
            {
                mouseCursor.SetNormalCursor();
                return;
            }

            var texture = cursors[index];
            var hotspot =
                index == TextIndex
                    ? new Vector2(texture.width / 2f, texture.height / 2f)
                    : Vector2.zero;

            Cursor.SetCursor(texture, hotspot, CursorMode.Auto);
            Cursor.visible = true;
        }
    }
}
