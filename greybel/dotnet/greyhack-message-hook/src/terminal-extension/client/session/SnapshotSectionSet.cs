using System;
using System.Collections.Generic;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>All sections are enabled by Hello.</summary>
    public readonly struct SnapshotSectionSet : IEquatable<SnapshotSectionSet>
    {
        public static readonly SnapshotSectionSet All = new SnapshotSectionSet(
            new[] { SnapshotSection.Terminal, SnapshotSection.Input, SnapshotSection.Stats }
        );

        private readonly uint mask;

        public SnapshotSectionSet(IEnumerable<SnapshotSection> sections)
        {
            mask = 0;
            foreach (SnapshotSection section in sections)
            {
                mask |= GetBit(section);
            }
        }

        public bool Contains(SnapshotSection section)
        {
            return (mask & GetBit(section)) != 0;
        }

        public bool Equals(SnapshotSectionSet other)
        {
            return mask == other.mask;
        }

        public override bool Equals(object obj)
        {
            return obj is SnapshotSectionSet other && Equals(other);
        }

        public override int GetHashCode()
        {
            return (int)mask;
        }

        private static uint GetBit(SnapshotSection section)
        {
            return 1u << (int)section;
        }
    }
}
