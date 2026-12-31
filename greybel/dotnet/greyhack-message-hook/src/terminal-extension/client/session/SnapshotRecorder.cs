using System.Collections.Generic;
using System.Linq;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// Mirrors Rust's SnapshotRecorder and tests/fixtures/snapshots.json. Any thread: the runtime's keys arrive on the
    /// network thread. Events of a section that is off are still recorded, but push no snapshot.
    /// </summary>
    public sealed class SnapshotRecorder
    {
        public const uint WindowMilliseconds = 1000;
        private const int PressLimit = 64;
        private const int FailureLimit = 16;
        private const int TransactionLimit = 16;

        private readonly History<KeyPress> presses = new History<KeyPress>(PressLimit);
        private readonly History<FailureEntry> failures = new History<FailureEntry>(FailureLimit);
        private readonly History<TransactionResult> transactions = new History<TransactionResult>(
            TransactionLimit
        );
        private readonly List<ushort> activeKeys = new List<ushort>();
        private readonly object sync = new object();
        private List<ushort> repeatKeys;
        private List<KeyRelease> releases;
        private uint pressCount;
        private uint failureCount;
        private uint truncationCount;
        private uint missingLineCount;
        private bool hasChange;
        private bool hasPrompt;
        private TerminalState? lastSnapshotState;
        private SnapshotSectionSet sections = SnapshotSectionSet.All;

        private uint changeCount;

        public uint ChangeCount
        {
            get
            {
                lock (sync)
                {
                    return changeCount;
                }
            }
        }

        public void RecordPress(ushort key, uint time)
        {
            lock (sync)
            {
                pressCount = unchecked(pressCount + 1);
                presses.Push(new KeyPress(pressCount, key, time), time);
                activeKeys.Remove(key);
                activeKeys.Add(key);
                MarkChange(SnapshotSection.Input);
            }
        }

        public void RecordActiveKey(ushort key)
        {
            lock (sync)
            {
                if (!activeKeys.Contains(key))
                {
                    activeKeys.Add(key);
                    MarkChange(SnapshotSection.Input);
                }
            }
        }

        public void RecordRelease(ushort key)
        {
            lock (sync)
            {
                if (activeKeys.Remove(key))
                {
                    MarkChange(SnapshotSection.Input);
                }
            }
        }

        /// <summary>The terminal lost focus, so it gets no key releases.</summary>
        public void ClearActiveKeys()
        {
            lock (sync)
            {
                if (activeKeys.Count > 0 || repeatKeys?.Count > 0)
                {
                    activeKeys.Clear();
                    repeatKeys?.Clear();
                    releases?.Clear();
                    MarkChange(SnapshotSection.Input);
                }
            }
        }

        /// <summary>Null when the terminal reports key releases.</summary>
        public void SetRepeatKeys(List<ushort> keys)
        {
            lock (sync)
            {
                bool isSame =
                    keys == null
                        ? repeatKeys == null
                        : repeatKeys != null && keys.SequenceEqual(repeatKeys);
                if (!isSame)
                {
                    repeatKeys = keys;
                    MarkChange(SnapshotSection.Input);
                }
            }
        }

        /// <summary>Null when the terminal reports key releases.</summary>
        public void SetReleases(List<KeyRelease> newReleases)
        {
            lock (sync)
            {
                bool isSame =
                    newReleases == null
                        ? releases == null
                        : releases != null
                            && newReleases.Count == releases.Count
                            && newReleases
                                .Zip(
                                    releases,
                                    (release, other) =>
                                        release.Key == other.Key && release.Time == other.Time
                                )
                                .All(isEqual => isEqual);
                if (!isSame)
                {
                    releases = newReleases;
                    MarkChange(SnapshotSection.Input);
                }
            }
        }

        public bool IsActive(ushort key)
        {
            lock (sync)
            {
                return activeKeys.Contains(key);
            }
        }

        /// <param name="kind">The failed command's variant index.</param>
        public void RecordFailure(uint kind, uint time)
        {
            lock (sync)
            {
                failureCount = unchecked(failureCount + 1);
                failures.Push(new FailureEntry(failureCount, kind), time);
                MarkChange(SnapshotSection.Stats);
            }
        }

        public void RecordTransaction(TransactionResult result, uint time)
        {
            lock (sync)
            {
                transactions.Push(result, time);
                MarkChange(SnapshotSection.Stats);
            }
        }

        public void RecordMissingLines(uint count)
        {
            lock (sync)
            {
                missingLineCount =
                    missingLineCount > uint.MaxValue - count
                        ? uint.MaxValue
                        : missingLineCount + count;
                MarkChange(SnapshotSection.Stats);
            }
        }

        public void RecordTruncation()
        {
            lock (sync)
            {
                truncationCount = unchecked(truncationCount + 1);
                MarkChange(SnapshotSection.Stats);
            }
        }

        public void SetSections(SnapshotSectionSet value)
        {
            lock (sync)
            {
                if (!sections.Equals(value))
                {
                    sections = value;
                    MarkChange();
                }
            }
        }

        /// <summary>A <c>user_input</c> prompt waits for its text: input written now would become that text.</summary>
        public void ShowPrompt()
        {
            lock (sync)
            {
                hasPrompt = true;
            }
        }

        /// <summary>
        /// The prompt got its text. Grey Hack emptied the program's input for it, so the next push goes out even without
        /// a change.
        /// </summary>
        public void FinishPrompt()
        {
            lock (sync)
            {
                hasPrompt = false;
                MarkChange();
            }
        }

        public bool HasPush(TerminalState state)
        {
            lock (sync)
            {
                return !hasPrompt
                    && (
                        hasChange
                        || !lastSnapshotState.HasValue
                        || IsChanged(lastSnapshotState.Value, state)
                    );
            }
        }

        /// <summary>Record expiry alone does not create a push.</summary>
        public Response.Snapshot TakePush(TerminalState state, uint time)
        {
            lock (sync)
            {
                return HasPush(state) ? CreateSnapshot(state, time) : null;
            }
        }

        public Response.Snapshot CreateSnapshot(TerminalState state, uint time)
        {
            lock (sync)
            {
                hasChange = false;
                lastSnapshotState = state;
                return new Response.Snapshot(
                    CommandBatch.Version,
                    time,
                    sections.Contains(SnapshotSection.Terminal)
                        ? new TerminalSection(
                            state.Width,
                            state.Height,
                            state.TextWidth,
                            state.TextHeight,
                            state.Dock
                        )
                        : null,
                    sections.Contains(SnapshotSection.Input) ? CreateInputSection(time) : null,
                    sections.Contains(SnapshotSection.Stats)
                        ? CreateStatsSection(state, time)
                        : null
                );
            }
        }

        private InputSection CreateInputSection(uint time)
        {
            return new InputSection(
                activeKeys.ToArray(),
                new KeyHistory(presses.Read(time, out bool hasTruncation), hasTruncation),
                repeatKeys?.ToArray(),
                releases?.ToArray()
            );
        }

        private StatsSection CreateStatsSection(TerminalState state, uint time)
        {
            return new StatsSection(
                new FailureHistory(
                    failures.Read(time, out bool hasFailureHistoryTruncation),
                    hasFailureHistoryTruncation
                ),
                new TransactionHistory(
                    transactions.Read(time, out bool hasTransactionHistoryTruncation),
                    hasTransactionHistoryTruncation
                ),
                truncationCount,
                missingLineCount,
                state.Memory
            );
        }

        private bool IsChanged(TerminalState previous, TerminalState state)
        {
            bool hasTerminalChange =
                previous.Width != state.Width
                || previous.Height != state.Height
                || previous.TextWidth != state.TextWidth
                || previous.TextHeight != state.TextHeight
                || previous.Dock != state.Dock;
            return (sections.Contains(SnapshotSection.Terminal) && hasTerminalChange)
                || (sections.Contains(SnapshotSection.Stats) && previous.Memory != state.Memory);
        }

        private void MarkChange(SnapshotSection section)
        {
            if (sections.Contains(section))
            {
                MarkChange();
            }
        }

        private void MarkChange()
        {
            hasChange = true;
            changeCount = unchecked(changeCount + 1);
        }

        private sealed class History<T>
        {
            private readonly Queue<KeyValuePair<T, uint>> entries =
                new Queue<KeyValuePair<T, uint>>();
            private readonly int limit;

            private uint? latestOverflowEntryTime;

            public History(int limit)
            {
                this.limit = limit;
            }

            public void Push(T value, uint time)
            {
                entries.Enqueue(new KeyValuePair<T, uint>(value, time));
                while (entries.Count > limit)
                {
                    latestOverflowEntryTime = entries.Dequeue().Value;
                }
            }

            public List<T> Read(uint time, out bool hasTruncation)
            {
                while (entries.Count > 0 && !IsRecent(entries.Peek().Value, time))
                {
                    entries.Dequeue();
                }
                if (
                    latestOverflowEntryTime.HasValue
                    && !IsRecent(latestOverflowEntryTime.Value, time)
                )
                {
                    latestOverflowEntryTime = null;
                }
                hasTruncation = latestOverflowEntryTime.HasValue;
                var values = new List<T>(entries.Count);
                foreach (KeyValuePair<T, uint> entry in entries)
                {
                    values.Add(entry.Key);
                }
                return values;
            }

            private static bool IsRecent(uint entryTime, uint time)
            {
                return unchecked(time - entryTime) < WindowMilliseconds;
            }
        }
    }
}
