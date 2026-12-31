using System;

namespace GreyHackMessageHook.TerminalExtension
{
    public readonly struct TerminalState : IEquatable<TerminalState>
    {
        public readonly uint Width;
        public readonly uint Height;
        public readonly uint TextWidth;
        public readonly uint TextHeight;
        public readonly DockSide Dock;
        public readonly uint Memory;

        public TerminalState(
            uint width,
            uint height,
            uint textWidth,
            uint textHeight,
            DockSide dock,
            uint memory
        )
        {
            Width = width;
            Height = height;
            TextWidth = textWidth;
            TextHeight = textHeight;
            Dock = dock;
            Memory = memory;
        }

        public bool Equals(TerminalState other)
        {
            return Width == other.Width
                && Height == other.Height
                && TextWidth == other.TextWidth
                && TextHeight == other.TextHeight
                && Dock == other.Dock
                && Memory == other.Memory;
        }

        public override bool Equals(object obj)
        {
            return obj is TerminalState other && Equals(other);
        }

        public override int GetHashCode()
        {
            return (int)(Width * 31 + Height * 17 + TextHeight * 7 + Memory);
        }
    }
}
