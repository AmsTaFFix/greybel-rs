using System;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// The palette's colors multiplied by each shade, <c>(channel * shade + 127) / 255</c>, built per shade on its
    /// first use, so resolving a pixel is a table read. At most 255 × 4096 colors.
    /// </summary>
    public sealed class PaletteShadeTable
    {
        public static readonly PaletteShadeTable Empty = new PaletteShadeTable(Array.Empty<Rgba>());

        public readonly Rgba[] Colors;

        public readonly Rgba[][] Rows = new Rgba[byte.MaxValue + 1][];

        public PaletteShadeTable(Rgba[] colors)
        {
            Colors = colors;
            Rows[byte.MaxValue] = colors;
        }

        public Rgba[] GetRow(byte shade)
        {
            Rgba[] row = Rows[shade];
            if (row != null)
            {
                return row;
            }
            row = new Rgba[Colors.Length];
            for (int index = 0; index < row.Length; index++)
            {
                row[index] = Colors[index].Darken(shade);
            }
            Rows[shade] = row;
            return row;
        }
    }
}
