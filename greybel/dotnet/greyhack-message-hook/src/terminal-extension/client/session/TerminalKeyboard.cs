using System.Collections.Generic;
using System.Linq;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>Unity key events arrive on the main thread and runtime input on the network thread.</summary>
    public sealed class TerminalKeyboard
    {
        private readonly SnapshotRecorder recorder;

        private readonly List<ActiveKey> activeKeys = new List<ActiveKey>();
        private readonly object sync = new object();

        private int keyDownCode;

        private List<ushort> inputKeys = new List<ushort>();

        public TerminalKeyboard(SnapshotRecorder recorder)
        {
            this.recorder = recorder;
        }

        /// <summary>Key code 0 identifies the character event after a key-down. Auto-repeat does not add a press.</summary>
        public void ReadKeyDown(int keyCode, string text, uint time)
        {
            lock (sync)
            {
                if (keyCode != 0)
                {
                    keyDownCode = keyCode;
                }
                else
                {
                    keyCode = keyDownCode;
                }
                ushort? key = text == null ? null : TerminalKey.Parse(text);
                if (keyCode == 0 || key == null || FindActiveKey(keyCode) >= 0)
                {
                    return;
                }
                activeKeys.Add(new ActiveKey(keyCode, key.Value));
                recorder.RecordPress(key.Value, time);
            }
        }

        public void ReadKeyUp(int keyCode)
        {
            lock (sync)
            {
                int index = FindActiveKey(keyCode);
                if (index < 0)
                {
                    return;
                }
                ushort key = activeKeys[index].Key;
                activeKeys.RemoveAt(index);
                if (!IsKeyActive(key) && !inputKeys.Contains(key))
                {
                    recorder.RecordRelease(key);
                }
            }
        }

        /// <summary>The terminal lost focus, so it gets no key-up events.</summary>
        public void ReleaseKeys()
        {
            lock (sync)
            {
                activeKeys.Clear();
                inputKeys.Clear();
                recorder.ClearActiveKeys();
            }
        }

        public void ReadInputKey(string text, uint time)
        {
            lock (sync)
            {
                ushort? key = text.Length == 0 ? null : TerminalKey.Parse(text);
                List<ushort> keys = key.HasValue
                    ? new List<ushort> { key.Value }
                    : new List<ushort>();
                if (keys.SequenceEqual(inputKeys))
                {
                    return;
                }
                ReadKeys(keys, keys, time);
            }
        }

        public void ReadInputKeys(
            IEnumerable<string> presses,
            IEnumerable<string> activeKeys,
            IEnumerable<string> repeatKeys,
            uint time,
            IReadOnlyDictionary<string, int> releaseDelays = null
        )
        {
            lock (sync)
            {
                ReadKeys(ParseKeys(presses), ParseKeys(activeKeys).Distinct().ToList(), time);
                recorder.SetRepeatKeys(
                    repeatKeys == null ? null : ParseKeys(repeatKeys).Distinct().ToList()
                );
                recorder.SetReleases(
                    repeatKeys == null ? null : CreateReleases(releaseDelays, time)
                );
            }
        }

        /// <summary>
        /// Delays are relative to <paramref name="time"/>. Sorting by key prevents dictionary order from marking unchanged input as changed.
        /// </summary>
        private static List<KeyRelease> CreateReleases(
            IReadOnlyDictionary<string, int> delays,
            uint time
        )
        {
            var releases = new List<KeyRelease>();
            if (delays == null)
            {
                return releases;
            }
            foreach (KeyValuePair<string, int> delay in delays)
            {
                ushort? key = string.IsNullOrEmpty(delay.Key) ? null : TerminalKey.Parse(delay.Key);
                if (key.HasValue && delay.Value > 0)
                {
                    releases.Add(new KeyRelease(key.Value, unchecked(time + (uint)delay.Value)));
                }
            }
            releases.Sort((release, other) => release.Key.CompareTo(other.Key));
            return releases;
        }

        private void ReadKeys(List<ushort> presses, List<ushort> activeKeys, uint time)
        {
            foreach (ushort key in presses)
            {
                recorder.RecordPress(key, time);
            }
            foreach (ushort key in activeKeys)
            {
                if (!presses.Contains(key) && !inputKeys.Contains(key))
                {
                    recorder.RecordActiveKey(key);
                }
            }
            foreach (ushort key in inputKeys.Concat(presses))
            {
                if (!activeKeys.Contains(key) && !IsKeyActive(key))
                {
                    recorder.RecordRelease(key);
                }
            }
            inputKeys = activeKeys;
        }

        private static List<ushort> ParseKeys(IEnumerable<string> texts)
        {
            var keys = new List<ushort>();
            foreach (string text in texts)
            {
                ushort? key = string.IsNullOrEmpty(text) ? null : TerminalKey.Parse(text);
                if (key.HasValue)
                {
                    keys.Add(key.Value);
                }
            }
            return keys;
        }

        private int FindActiveKey(int keyCode)
        {
            for (int index = 0; index < activeKeys.Count; index++)
            {
                if (activeKeys[index].KeyCode == keyCode)
                {
                    return index;
                }
            }
            return -1;
        }

        private bool IsKeyActive(ushort key)
        {
            foreach (ActiveKey activeKey in activeKeys)
            {
                if (activeKey.Key == key)
                {
                    return true;
                }
            }
            return false;
        }

        private readonly struct ActiveKey
        {
            public readonly int KeyCode;

            public readonly ushort Key;

            public ActiveKey(int keyCode, ushort key)
            {
                KeyCode = keyCode;
                Key = key;
            }
        }
    }
}
