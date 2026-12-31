using System.Collections.Generic;
using GreyHackBrowser.Native;
using UnityEngine;

namespace GreyHackBrowser.GameBrowser
{
    internal static class KeyCodeTable
    {
        private static readonly Dictionary<KeyCode, int> VirtualKeyCodes = new Dictionary<
            KeyCode,
            int
        >
        {
            { KeyCode.Backspace, 0x08 },
            { KeyCode.Delete, 0x2E },
            { KeyCode.Tab, 0x09 },
            { KeyCode.Clear, 0x0C },
            { KeyCode.Return, 0x0D },
            { KeyCode.Pause, 0x13 },
            { KeyCode.Escape, 0x1B },
            { KeyCode.Space, 0x20 },
            { KeyCode.UpArrow, 0x26 },
            { KeyCode.DownArrow, 0x28 },
            { KeyCode.LeftArrow, 0x25 },
            { KeyCode.RightArrow, 0x27 },
            { KeyCode.Insert, 0x2D },
            { KeyCode.Home, 0x24 },
            { KeyCode.End, 0x23 },
            { KeyCode.PageUp, 0x21 },
            { KeyCode.PageDown, 0x22 },
            { KeyCode.Keypad0, 0x60 },
            { KeyCode.Keypad1, 0x61 },
            { KeyCode.Keypad2, 0x62 },
            { KeyCode.Keypad3, 0x63 },
            { KeyCode.Keypad4, 0x64 },
            { KeyCode.Keypad5, 0x65 },
            { KeyCode.Keypad6, 0x66 },
            { KeyCode.Keypad7, 0x67 },
            { KeyCode.Keypad8, 0x68 },
            { KeyCode.Keypad9, 0x69 },
            { KeyCode.KeypadMultiply, 0x6A },
            { KeyCode.KeypadDivide, 0x6F },
            { KeyCode.KeypadPlus, 0x6B },
            { KeyCode.KeypadMinus, 0x6D },
            { KeyCode.F1, 0x70 },
            { KeyCode.F2, 0x71 },
            { KeyCode.F3, 0x72 },
            { KeyCode.F4, 0x73 },
            { KeyCode.F5, 0x74 },
            { KeyCode.F6, 0x75 },
            { KeyCode.F7, 0x76 },
            { KeyCode.F8, 0x77 },
            { KeyCode.F9, 0x78 },
            { KeyCode.F10, 0x79 },
            { KeyCode.F11, 0x7A },
            { KeyCode.F12, 0x7B },
            { KeyCode.Alpha0, 0x30 },
            { KeyCode.Alpha1, 0x31 },
            { KeyCode.Alpha2, 0x32 },
            { KeyCode.Alpha3, 0x33 },
            { KeyCode.Alpha4, 0x34 },
            { KeyCode.Alpha5, 0x35 },
            { KeyCode.Alpha6, 0x36 },
            { KeyCode.Alpha7, 0x37 },
            { KeyCode.Alpha8, 0x38 },
            { KeyCode.Alpha9, 0x39 },
            { KeyCode.Period, 0xBE },
            { KeyCode.Comma, 0xBC },
            { KeyCode.Plus, 0xBB },
            { KeyCode.Minus, 0xBD },
            { KeyCode.Slash, 0xBF },
            { KeyCode.Semicolon, 0xBA },
            { KeyCode.Equals, 0xBB },
            { KeyCode.LeftBracket, 0xDB },
            { KeyCode.RightBracket, 0xDD },
            { KeyCode.Backslash, 0xDC },
            { KeyCode.BackQuote, 0xC0 },
            { KeyCode.Quote, 0xDE },
            { KeyCode.A, 0x41 },
            { KeyCode.B, 0x42 },
            { KeyCode.C, 0x43 },
            { KeyCode.D, 0x44 },
            { KeyCode.E, 0x45 },
            { KeyCode.F, 0x46 },
            { KeyCode.G, 0x47 },
            { KeyCode.H, 0x48 },
            { KeyCode.I, 0x49 },
            { KeyCode.J, 0x4A },
            { KeyCode.K, 0x4B },
            { KeyCode.L, 0x4C },
            { KeyCode.M, 0x4D },
            { KeyCode.N, 0x4E },
            { KeyCode.O, 0x4F },
            { KeyCode.P, 0x50 },
            { KeyCode.Q, 0x51 },
            { KeyCode.R, 0x52 },
            { KeyCode.S, 0x53 },
            { KeyCode.T, 0x54 },
            { KeyCode.U, 0x55 },
            { KeyCode.V, 0x56 },
            { KeyCode.W, 0x57 },
            { KeyCode.X, 0x58 },
            { KeyCode.Y, 0x59 },
            { KeyCode.Z, 0x5A },
            { KeyCode.LeftShift, 0xA0 },
            { KeyCode.RightShift, 0xA1 },
            { KeyCode.LeftControl, 0xA2 },
            { KeyCode.RightControl, 0xA3 },
            { KeyCode.LeftAlt, 0x12 },
            { KeyCode.RightAlt, 0x12 },
        };

        /// <summary>
        /// Ultralight recommends raw key events for physical keys and character events for text. The paste shortcut
        /// offers the page the system clipboard; pages read no clipboard otherwise.
        /// </summary>
        public static void Fire(BrowserView view, Event keyEvent)
        {
            var modifiers = ToModifiers(keyEvent);
            bool hasMapping = VirtualKeyCodes.TryGetValue(keyEvent.keyCode, out int virtualKeyCode);

            if (keyEvent.type == EventType.KeyUp)
            {
                if (hasMapping)
                    view.FireKey(BrowserKeyAction.Up, virtualKeyCode, modifiers, '\0');

                return;
            }

            if (keyEvent.type != EventType.KeyDown)
                return;

            if (hasMapping)
            {
                string clipboard = IsPaste(keyEvent) ? GUIUtility.systemCopyBuffer : null;

                view.FireKey(
                    BrowserKeyAction.RawDown,
                    virtualKeyCode,
                    modifiers,
                    '\0',
                    clipboard,
                    IsClipboardWrite(keyEvent)
                );
            }

            char character = keyEvent.character;

            if (keyEvent.keyCode == KeyCode.Return)
                character = '\r';
            else if (keyEvent.keyCode == KeyCode.Tab)
                character = '\t';

            if (
                character == '\r'
                || character == '\t'
                || (character != '\0' && !char.IsControl(character))
            )
                view.FireKey(BrowserKeyAction.Character, 0, modifiers, character);
        }

        private static bool IsPaste(Event keyEvent) =>
            keyEvent.keyCode == KeyCode.V && (keyEvent.control || keyEvent.command);

        private static bool IsClipboardWrite(Event keyEvent) =>
            (keyEvent.keyCode == KeyCode.C || keyEvent.keyCode == KeyCode.X)
            && (keyEvent.control || keyEvent.command);

        private static BrowserKeyModifier ToModifiers(Event keyEvent)
        {
            BrowserKeyModifier modifiers = 0;

            if (keyEvent.shift)
                modifiers |= BrowserKeyModifier.Shift;

            if (keyEvent.alt)
                modifiers |= BrowserKeyModifier.Alt;

            if (keyEvent.control)
                modifiers |= BrowserKeyModifier.Control;

            if (keyEvent.command)
                modifiers |= BrowserKeyModifier.Meta;

            return modifiers;
        }
    }
}
