using GreyHackMessageHook.TerminalExtension;

namespace GreyHackMessageHook.Tests.Support;

internal static class SceneCommandFactory
{
    public static readonly Placement Identity = new Placement(0, 0, 0, 1, 1);

    public static readonly Point NoPivot = new Point(0, 0);

    public static SceneModel ShowOnePixel()
    {
        return SceneFixture.Apply(
            new Command.Palette(0, new uint[] { 0xff0000ff, 0x00ff00ff }),
            new Command.Image(1, 1, 1, false, NoPivot, new ushort[] { 0 }),
            new Command.Scene(SceneKind.Flat, new SceneRectangle(0, 0, 4, 4), 1, 255),
            new Command.Sprite(1, 1, new Area(0, 0, 1, 1), true, NoPivot, Identity, 0),
            new Command.Show()
        );
    }

    public static Command CreateWidePalette()
    {
        uint[] colors = new uint[300];
        Array.Fill(colors, 0xff0000ffu);
        return new Command.Palette(0, colors);
    }

    public static Command CreateImage(uint image, uint width, uint height, ushort index)
    {
        ushort[] pixels = new ushort[width * height];
        Array.Fill(pixels, index);
        return new Command.Image(image, width, height, false, NoPivot, pixels);
    }

    public static Command CreateBlit(uint image, uint source, byte shade)
    {
        var pixel = new Area(0, 0, 1, 1);
        return new Command.Blit(image, source, pixel, pixel, shade);
    }

    public static SceneModel CreateScene() =>
        SceneFixture.Apply(new Command.Scene(SceneKind.Flat, new SceneRectangle(0, 0, 8, 8), 1, 0));

    public static Command CreateSegment(uint id) =>
        new Command.Segment(id, 0, 0, 1, 0, 0xffffffff, 1, Identity, 0);

    public static Command CreateText(uint id) =>
        new Command.Text(id, "a", 8, 0xffffffff, false, Identity, 0);

    /// <summary>Doom R_DrawColumn stepping: advance by dv per row and wrap the 16.16 position at the source height.</summary>
    public static IEnumerable<(int Y, int SourceY)> StepReferenceColumn(
        Column column,
        uint sourceHeight
    )
    {
        long position = column.V;
        for (long row = 0; row < column.Height; row++)
        {
            long y = column.Top + row;
            if (y >= 0 && y < 4096)
            {
                long sourceY = (position >> 16) % sourceHeight;
                yield return ((int)y, (int)(sourceY < 0 ? sourceY + sourceHeight : sourceY));
            }
            position += column.Dv;
        }
    }

    public static List<(int X, int Y)> TraceReferenceLine(Line line)
    {
        var points = new List<(int X, int Y)>();
        int x = line.X0;
        int y = line.Y0;
        long dx = Math.Abs((long)line.X1 - line.X0);
        long dy = Math.Abs((long)line.Y1 - line.Y0);
        int stepX =
            line.X0 < line.X1 ? 1
            : line.X0 > line.X1 ? -1
            : 0;
        int stepY =
            line.Y0 < line.Y1 ? 1
            : line.Y0 > line.Y1 ? -1
            : 0;
        long error = (dx >= dy ? dx : dy) / 2;
        while (true)
        {
            points.Add((x, y));
            if (dx >= dy ? x == line.X1 : y == line.Y1)
            {
                break;
            }
            if (dx >= dy)
            {
                x += stepX;
                error -= dy;
                if (error < 0)
                {
                    y += stepY;
                    error += dx;
                }
            }
            else
            {
                y += stepY;
                error -= dx;
                if (error < 0)
                {
                    x += stepX;
                    error += dy;
                }
            }
        }
        return points;
    }
}
