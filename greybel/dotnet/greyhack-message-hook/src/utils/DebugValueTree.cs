using System.Collections.Generic;
using System.Runtime.CompilerServices;
using GreyHackMessageHook.Payloads;
using Miniscript;

namespace GreyHackMessageHook
{
    public static class DebugValueTree
    {
        private const int Depth = 3;

        private const int ItemLimit = 200;

        private const int TextDepth = 4;

        private const int TextLength = 512;

        public static List<DebugEntry> CreateEntries(ValMap map)
        {
            if (map == null)
            {
                return new List<DebugEntry>();
            }
            return WriteChildren(map, Depth, new HashSet<object>(new IdentityComparer()));
        }

        public static DebugValue CreateNode(Value value)
        {
            return CreateNode(value, Depth, new HashSet<object>(new IdentityComparer()));
        }

        private static DebugValue CreateNode(Value value, int depth, HashSet<object> ancestors)
        {
            string typeName = GetTypeName(value);
            string text = GetText(value);
            if (!(value is ValList) && !(value is ValMap))
            {
                return new DebugValue(typeName, text);
            }
            if (depth == 0 || ancestors.Contains(value))
            {
                return new DebugValue(typeName, text, truncated: true);
            }
            ancestors.Add(value);
            List<DebugEntry> children = WriteChildren(value, depth - 1, ancestors);
            ancestors.Remove(value);
            return new DebugValue(typeName, text, children);
        }

        private static List<DebugEntry> WriteChildren(
            Value value,
            int depth,
            HashSet<object> ancestors
        )
        {
            var entries = new List<DebugEntry>();
            if (value is ValList list)
            {
                for (int index = 0; index < list.values.Count && index < ItemLimit; index++)
                {
                    string name = index.ToString(System.Globalization.CultureInfo.InvariantCulture);
                    entries.Add(
                        new DebugEntry(
                            name,
                            "[" + name + "]",
                            CreateNode(list.values[index], depth, ancestors)
                        )
                    );
                }
            }
            else if (value is ValMap map)
            {
                foreach (KeyValuePair<Value, Value> pair in map.map)
                {
                    if (entries.Count == ItemLimit)
                    {
                        break;
                    }
                    if (pair.Key == null)
                    {
                        continue;
                    }
                    entries.Add(
                        new DebugEntry(
                            pair.Key is ValString key ? key.value : GetText(pair.Key),
                            GetAccessor(pair.Key),
                            CreateNode(pair.Value, depth, ancestors)
                        )
                    );
                }
            }
            return entries;
        }

        private static string GetAccessor(Value key)
        {
            if (key is ValString text)
            {
                return "[\"" + text.value.Replace("\"", "\"\"") + "\"]";
            }
            if (key is ValNumber)
            {
                return "[" + key.CodeForm(null, 1) + "]";
            }
            return null;
        }

        private static string GetTypeName(Value value)
        {
            switch (value)
            {
                case null:
                case ValNull _:
                    return "null";
                case ValNumber _:
                    return "number";
                case ValString _:
                    return "string";
                case ValList _:
                    return "list";
                case ValMap _:
                    return "map";
                case ValFunction _:
                    return "function";
                default:
                    return value.GetType().Name;
            }
        }

        private static string GetText(Value value)
        {
            string text = value == null ? "null" : value.CodeForm(null, TextDepth);
            return text.Length > TextLength ? text.Substring(0, TextLength) + "..." : text;
        }

        private sealed class IdentityComparer : IEqualityComparer<object>
        {
            public new bool Equals(object left, object right) => ReferenceEquals(left, right);

            public int GetHashCode(object value) => RuntimeHelpers.GetHashCode(value);
        }
    }
}
