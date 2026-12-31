#nullable enable
using System;
using System.Collections.Generic;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// A key as a snapshot carries it: the <see cref="Key"/> value of a key <c>poll_input</c> names, such as
    /// <c>LeftArrow</c>, else the UTF-16 code unit of the one character <c>poll_input</c> returns. Grey Hack never
    /// returns control characters, so the named keys take values below the first printable character.
    /// </summary>
    public static class TerminalKey
    {
        private const ushort FirstCharacter = 32;

        private static readonly Dictionary<string, ushort> KeyNameTable = CreateKeyNameTable();

        public static ushort? Parse(string text)
        {
            if (KeyNameTable.TryGetValue(text, out ushort code))
            {
                return code;
            }
            if (text.Length != 1 || IsControl(text[0]))
            {
                return null;
            }
            return text[0];
        }

        public static string? ToText(ushort code)
        {
            if (code < FirstCharacter)
            {
                return Enum.IsDefined(typeof(Key), (uint)code) ? ((Key)code).ToString() : null;
            }
            if (IsControl(code) || char.IsSurrogate((char)code))
            {
                return null;
            }
            return ((char)code).ToString();
        }

        private static bool IsControl(int unit)
        {
            return unit < FirstCharacter || (unit >= 0x7f && unit <= 0x9f);
        }

        private static Dictionary<string, ushort> CreateKeyNameTable()
        {
            var keys = new Dictionary<string, ushort>(StringComparer.Ordinal);
            foreach (Key key in Enum.GetValues(typeof(Key)))
            {
                keys[key.ToString()] = (ushort)key;
            }
            return keys;
        }
    }
}
