using System;
using System.Collections.Generic;
using System.Threading;

namespace GreyHackMessageHook.TerminalExtension
{
    public sealed class SceneImage
    {
        public const long ColorMemory = 4;
        public const long ShadeMemory = 1;
        public const long OverlayMemory = 4 + 4;

        public readonly int Width;
        public readonly int Height;
        private byte[] narrowIndices;
        private ushort[] wideIndices;
        private byte[] shades;

        /// <summary>Null until the first blend; alpha 0 marks a pixel without an overlay.</summary>
        private Rgba[] overlay;
        private int overlayCount;

        /// <summary>Dynamic images release cached colors after this many shows without a pixel change.</summary>
        private const int StableShowLimit = 60;

        /// <summary>Resolved colors cached between shows; null after a mutation or palette change.</summary>
        private Rgba[] colors;

        /// <summary>Previous resolution buffer, available because displays read only the newest frame.</summary>
        private Rgba[] spareColors;
        private Rgba[] lastColors;
        private bool hasChange = true;
        private bool isDynamic;
        private int stableShowCount;
        private FrameImage lazyFrame;

        private static long resolutionCount;
        public long Version { get; private set; }

        /// <summary>Sprite and billboard pivot in pixels from the top left.</summary>
        public Point Pivot { get; set; }

        public SceneImage(int width, int height, ushort[] indices)
        {
            Width = width;
            Height = height;
            if (NeedsWide(indices))
            {
                wideIndices = indices;
            }
            else
            {
                narrowIndices = new byte[indices.Length];
                for (int pixel = 0; pixel < indices.Length; pixel++)
                {
                    narrowIndices[pixel] = (byte)indices[pixel];
                }
            }
        }

        public SceneImage(
            int width,
            int height,
            ushort[] indices,
            bool isWide,
            IReadOnlyList<byte> pixelShades,
            IReadOnlyList<BlendPixel> blends
        )
            : this(width, height, indices)
        {
            Prepare(isWide, false);
            if (pixelShades.Count > 0)
            {
                shades = new byte[PixelCount];
                for (int pixel = 0; pixel < shades.Length; pixel++)
                {
                    shades[pixel] = pixelShades[pixel];
                }
            }
            foreach (BlendPixel blend in blends)
            {
                SetOverlay((int)blend.Pixel, Rgba.FromRgba(blend.Color));
            }
        }

        private SceneImage(int width, int height)
        {
            Width = width;
            Height = height;
        }

        public bool IsWide => wideIndices != null;

        public bool HasShades => shades != null;

        private int PixelCount => Width * Height;

        public static bool IsWideIndex(ushort index)
        {
            return index > byte.MaxValue;
        }

        public static bool NeedsWide(IReadOnlyList<ushort> pixels)
        {
            for (int index = 0; index < pixels.Count; index++)
            {
                if (IsWideIndex(pixels[index]))
                {
                    return true;
                }
            }
            return false;
        }

        public static long GetUploadMemory(
            long pixelCount,
            IReadOnlyList<ushort> pixels,
            bool isWide,
            bool hasShades,
            int blendCount
        )
        {
            return pixelCount
                    * (
                        GetIndexMemory(isWide || NeedsWide(pixels))
                        + ColorMemory
                        + (hasShades ? ShadeMemory : 0)
                    )
                + blendCount * OverlayMemory;
        }

        public static void CheckAdditions(
            long count,
            IReadOnlyList<byte> shades,
            IReadOnlyList<BlendPixel> blends
        )
        {
            if (shades.Count > 0 && shades.Count != count)
            {
                throw new TerminalCommandException(
                    $"the command has {shades.Count} shades; {count} or none are needed"
                );
            }
            long next = 0;
            foreach (BlendPixel blend in blends)
            {
                if (blend.Pixel < next || blend.Pixel >= count)
                {
                    throw new TerminalCommandException(
                        $"blend pixel {blend.Pixel} isn't past the previous one and inside the image's {count} pixels"
                    );
                }
                if (Rgba.FromRgba(blend.Color).A == 0)
                {
                    throw new TerminalCommandException(
                        $"the blend of pixel {blend.Pixel} has alpha 0"
                    );
                }
                next = (long)blend.Pixel + 1;
            }
        }

        public long GetMemory()
        {
            return (long)PixelCount
                    * (GetIndexMemory(IsWide) + ColorMemory + (HasShades ? ShadeMemory : 0))
                + overlayCount * OverlayMemory;
        }

        public long GetGrowth(bool isWide, bool hasShades)
        {
            long indexGrowth = isWide && !IsWide ? GetIndexMemory(true) - GetIndexMemory(false) : 0;
            long shadeGrowth = hasShades && !HasShades ? ShadeMemory : 0;
            return PixelCount * (indexGrowth + shadeGrowth);
        }

        public void Prepare(bool isWide, bool hasShades)
        {
            if (isWide && narrowIndices != null)
            {
                wideIndices = new ushort[narrowIndices.Length];
                for (int pixel = 0; pixel < narrowIndices.Length; pixel++)
                {
                    wideIndices[pixel] = narrowIndices[pixel];
                }
                narrowIndices = null;
            }
            if (hasShades && shades == null)
            {
                shades = new byte[PixelCount];
                Array.Fill(shades, byte.MaxValue);
            }
        }

        private static long GetIndexMemory(bool isWide)
        {
            return isWide ? 2 : 1;
        }

        private ushort GetIndex(int pixel)
        {
            return narrowIndices != null ? narrowIndices[pixel] : wideIndices[pixel];
        }

        private byte GetShade(int pixel)
        {
            return shades != null ? shades[pixel] : byte.MaxValue;
        }

        private bool HasOverlay(int pixel)
        {
            return overlayCount > 0 && overlay[pixel].A != 0;
        }

        public void ClearColors()
        {
            colors = null;
            hasChange = true;
            stableShowCount = 0;
            if (lazyFrame != null)
            {
                isDynamic = true;
            }
        }

        public FrameImage CreateFrame(PaletteShadeTable palette)
        {
            if (isDynamic && !hasChange && ++stableShowCount >= StableShowLimit)
            {
                isDynamic = false;
                colors = null;
                lastColors = null;
                spareColors = null;
            }
            if (isDynamic)
            {
                lazyFrame = null;
                return new FrameImage(this, palette, Resolve(palette));
            }
            UpdateVersion();
            lazyFrame = new FrameImage(this, palette, null);
            return lazyFrame;
        }

        public Rgba[] CreateColors(PaletteShadeTable palette)
        {
            var result = new Rgba[PixelCount];
            ResolveInto(result, palette);
            return result;
        }

        public unsafe void ResolveInto(Rgba* target, PaletteShadeTable palette)
        {
            int paletteLength = palette.Colors.Length;
            Rgba[][] rows = palette.Rows;
            Rgba[] blends = overlayCount > 0 ? overlay : null;
            byte[] narrow = narrowIndices;
            ushort[] wide = wideIndices;
            byte[] pixelShades = shades;
            int count = PixelCount;
            for (int pixel = 0; pixel < count; pixel++)
            {
                if (blends != null && blends[pixel].A != 0)
                {
                    target[pixel] = blends[pixel];
                    continue;
                }
                int index = narrow != null ? narrow[pixel] : wide[pixel];
                if (index >= paletteLength)
                {
                    target[pixel] = default;
                    continue;
                }
                byte shade = pixelShades != null ? pixelShades[pixel] : byte.MaxValue;
                Rgba[] row = rows[shade] ?? palette.GetRow(shade);
                target[pixel] = row[index];
            }
        }

        private Rgba[] Resolve(PaletteShadeTable palette)
        {
            if (colors != null)
            {
                return colors;
            }
            Rgba[] result = spareColors ?? new Rgba[PixelCount];
            ResolveInto(result, palette);
            spareColors = lastColors;
            lastColors = result;
            colors = result;
            UpdateVersion();
            return result;
        }

        private unsafe void ResolveInto(Rgba[] result, PaletteShadeTable palette)
        {
            fixed (Rgba* target = result)
            {
                ResolveInto(target, palette);
            }
        }

        private void UpdateVersion()
        {
            if (hasChange)
            {
                hasChange = false;
                Version = Interlocked.Increment(ref resolutionCount);
            }
        }

        private void BeginChange()
        {
            if (lazyFrame != null)
            {
                lazyFrame.Restore();
                lazyFrame = null;
                isDynamic = true;
            }
        }

        public void Replace(ushort[] indices)
        {
            BeginChange();
            if (narrowIndices != null)
            {
                for (int pixel = 0; pixel < narrowIndices.Length; pixel++)
                {
                    narrowIndices[pixel] = (byte)indices[pixel];
                }
            }
            else
            {
                Array.Copy(indices, wideIndices, wideIndices.Length);
            }
            if (shades != null)
            {
                Array.Fill(shades, byte.MaxValue);
            }
            if (overlay != null)
            {
                Array.Clear(overlay, 0, overlay.Length);
            }
            overlayCount = 0;
            Change();
        }

        public void Patch(Area area, ushort[] pixels)
        {
            BeginChange();
            for (int index = 0; index < pixels.Length; index++)
            {
                Write(
                    SaturatingAdd(area.X, index % (int)area.Width),
                    SaturatingAdd(area.Y, index / (int)area.Width),
                    pixels[index]
                );
            }
            Change();
        }

        public void Fill(Area area, ushort color)
        {
            BeginChange();
            int left = Math.Max(area.X, 0);
            int top = Math.Max(area.Y, 0);
            int right = (int)Math.Min((long)area.X + area.Width, Width);
            int bottom = (int)Math.Min((long)area.Y + area.Height, Height);
            for (int y = top; y < bottom; y++)
            {
                for (int x = left; x < right; x++)
                {
                    Write(x, y, color);
                }
            }
            Change();
        }

        public void Blit(
            SceneImage source,
            Area area,
            Area sourceArea,
            byte shade,
            PaletteShadeTable palette
        )
        {
            if (area.Width == 0 || area.Height == 0)
            {
                return;
            }
            BeginChange();
            long firstColumn = Math.Max(0, -(long)area.X);
            long lastColumn = Math.Min(area.Width, (long)Width - area.X);
            long firstRow = Math.Max(0, -(long)area.Y);
            long lastRow = Math.Min(area.Height, (long)Height - area.Y);
            for (long row = firstRow; row < lastRow; row++)
            {
                int sourceY = SaturatingAdd(
                    sourceArea.Y,
                    ScaleOffset(row, sourceArea.Height, area.Height)
                );
                for (long column = firstColumn; column < lastColumn; column++)
                {
                    int sourceX = SaturatingAdd(
                        sourceArea.X,
                        ScaleOffset(column, sourceArea.Width, area.Width)
                    );
                    if (source.Contains(sourceX, sourceY))
                    {
                        Draw(
                            (int)(area.X + column),
                            (int)(area.Y + row),
                            source,
                            sourceY * source.Width + sourceX,
                            shade,
                            palette
                        );
                    }
                }
            }
            Change();
        }

        public void DrawColumns(
            SceneImage source,
            IReadOnlyList<Column> columns,
            PaletteShadeTable palette
        )
        {
            BeginChange();
            byte[] sourceNarrow = source.narrowIndices;
            ushort[] sourceWide = source.wideIndices;
            byte[] sourceShades = source.shades;
            bool sourceHasOverlay = source.overlayCount > 0;
            byte[] narrow = narrowIndices;
            ushort[] wide = wideIndices;
            byte[] targetShades = shades;
            int sourceWidth = source.Width;
            int sourceHeight = source.Height;
            Rgba[] paletteColors = palette.Colors;
            foreach (Column column in columns)
            {
                if (column.X < 0 || column.X >= Width || column.SourceX >= (uint)sourceWidth)
                {
                    continue;
                }
                bool hasOverlay = overlayCount > 0 || sourceHasOverlay;
                long bottom = Math.Min((long)column.Top + column.Height, Height);
                int top = Math.Max(0, column.Top);
                long position = column.V + (long)column.Dv * ((long)top - column.Top);
                for (int y = top; y < bottom; y++, position += column.Dv)
                {
                    // Int division where the source row fits an int, as it does unless a step is huge.
                    long shiftedRow = position >> 16;
                    int row =
                        (int)shiftedRow == shiftedRow
                            ? (int)shiftedRow % sourceHeight
                            : (int)(shiftedRow % sourceHeight);
                    if (row < 0)
                    {
                        row += sourceHeight;
                    }
                    int sourcePixel = row * sourceWidth + (int)column.SourceX;
                    ushort index =
                        sourceNarrow != null ? sourceNarrow[sourcePixel] : sourceWide[sourcePixel];
                    // An opaque unshaded source pixel inline, any other through Draw: a call per pixel is costly in Unity's Mono.
                    if (
                        !hasOverlay
                        && index < paletteColors.Length
                        && paletteColors[index].A == byte.MaxValue
                        && (sourceShades == null || sourceShades[sourcePixel] == byte.MaxValue)
                    )
                    {
                        int pixel = y * Width + column.X;
                        if (narrow != null)
                        {
                            narrow[pixel] = (byte)index;
                        }
                        else
                        {
                            wide[pixel] = index;
                        }
                        if (targetShades != null)
                        {
                            targetShades[pixel] = column.Shade;
                        }
                        continue;
                    }
                    Draw(column.X, y, source, sourcePixel, column.Shade, palette);
                    hasOverlay = overlayCount > 0 || sourceHasOverlay;
                }
            }
            Change();
        }

        public void DrawSpans(
            SceneImage source,
            IReadOnlyList<Span> spans,
            PaletteShadeTable palette
        )
        {
            BeginChange();
            byte[] sourceNarrow = source.narrowIndices;
            ushort[] sourceWide = source.wideIndices;
            byte[] sourceShades = source.shades;
            bool sourceHasOverlay = source.overlayCount > 0;
            byte[] narrow = narrowIndices;
            ushort[] wide = wideIndices;
            byte[] targetShades = shades;
            int sourceWidth = source.Width;
            int sourceHeight = source.Height;
            Rgba[] paletteColors = palette.Colors;
            foreach (Span span in spans)
            {
                if (span.Y < 0 || span.Y >= Height)
                {
                    continue;
                }
                bool hasOverlay = overlayCount > 0 || sourceHasOverlay;
                int first = Math.Max(0, span.X1);
                int end = (int)Math.Min(span.X2, (long)Width);
                long u = span.U + (long)span.Du * ((long)first - span.X1);
                long v = span.V + (long)span.Dv * ((long)first - span.X1);
                int rowStart = span.Y * Width;
                for (int x = first; x < end; x++, u += span.Du, v += span.Dv)
                {
                    // Integer 16.16 positions pick the same pixel as flooring the exact position modulo the size.
                    long shiftedX = u >> 16;
                    long shiftedY = v >> 16;
                    int sourceX =
                        (int)shiftedX == shiftedX
                            ? (int)shiftedX % sourceWidth
                            : (int)(shiftedX % sourceWidth);
                    int sourceY =
                        (int)shiftedY == shiftedY
                            ? (int)shiftedY % sourceHeight
                            : (int)(shiftedY % sourceHeight);
                    if (sourceX < 0)
                    {
                        sourceX += sourceWidth;
                    }
                    if (sourceY < 0)
                    {
                        sourceY += sourceHeight;
                    }
                    int sourcePixel = sourceY * sourceWidth + sourceX;
                    ushort index =
                        sourceNarrow != null ? sourceNarrow[sourcePixel] : sourceWide[sourcePixel];
                    if (
                        !hasOverlay
                        && index < paletteColors.Length
                        && paletteColors[index].A == byte.MaxValue
                        && (sourceShades == null || sourceShades[sourcePixel] == byte.MaxValue)
                    )
                    {
                        if (narrow != null)
                        {
                            narrow[rowStart + x] = (byte)index;
                        }
                        else
                        {
                            wide[rowStart + x] = index;
                        }
                        if (targetShades != null)
                        {
                            targetShades[rowStart + x] = span.Shade;
                        }
                        continue;
                    }
                    Draw(x, span.Y, source, sourcePixel, span.Shade, palette);
                    hasOverlay = overlayCount > 0 || sourceHasOverlay;
                }
            }
            Change();
        }

        public void DrawLines(IReadOnlyList<Line> lines)
        {
            BeginChange();
            foreach (Line line in lines)
            {
                DrawLine(line);
            }
            Change();
        }

        public SceneImage Copy()
        {
            var copy = new SceneImage(Width, Height)
            {
                narrowIndices = (byte[])narrowIndices?.Clone(),
                wideIndices = (ushort[])wideIndices?.Clone(),
                shades = (byte[])shades?.Clone(),
            };
            if (overlay != null)
            {
                copy.overlay = (Rgba[])overlay.Clone();
                copy.overlayCount = overlayCount;
            }
            return copy;
        }

        private void Change()
        {
            colors = null;
            hasChange = true;
            stableShowCount = 0;
        }

        private bool Contains(int x, int y)
        {
            return x >= 0 && y >= 0 && x < Width && y < Height;
        }

        private void Write(int x, int y, ushort color)
        {
            if (Contains(x, y))
            {
                Set(y * Width + x, color, byte.MaxValue);
            }
        }

        /// <summary>Prepare establishes the index width and shade storage required by the command.</summary>
        private void Set(int pixel, ushort color, byte shade)
        {
            if (narrowIndices != null)
            {
                narrowIndices[pixel] = (byte)color;
            }
            else
            {
                wideIndices[pixel] = color;
            }
            if (shades != null)
            {
                shades[pixel] = shade;
            }
            if (HasOverlay(pixel))
            {
                overlay[pixel] = default;
                overlayCount--;
            }
        }

        private Rgba ResolvePixel(int pixel, PaletteShadeTable palette)
        {
            if (HasOverlay(pixel))
            {
                return overlay[pixel];
            }
            ushort index = GetIndex(pixel);
            if (index >= palette.Colors.Length)
            {
                return default;
            }
            return palette.GetRow(GetShade(pixel))[index];
        }

        private void Draw(
            int x,
            int y,
            SceneImage source,
            int sourcePixel,
            byte shade,
            PaletteShadeTable palette
        )
        {
            int pixel = y * Width + x;
            if (source.HasOverlay(sourcePixel))
            {
                Rgba blend = source.overlay[sourcePixel].Darken(shade);
                if (blend.A != byte.MaxValue)
                {
                    blend = blend.BlendOver(ResolvePixel(pixel, palette));
                }
                SetOverlay(pixel, blend);
                return;
            }
            ushort index = source.GetIndex(sourcePixel);
            if (index >= palette.Colors.Length)
            {
                return;
            }
            Rgba color = palette.Colors[index];
            if (color.A == 0)
            {
                return;
            }
            byte shadeProduct = CombineShades(source.GetShade(sourcePixel), shade);
            if (color.A == byte.MaxValue)
            {
                Set(pixel, index, shadeProduct);
                return;
            }
            SetOverlay(
                pixel,
                palette.GetRow(shadeProduct)[index].BlendOver(ResolvePixel(pixel, palette))
            );
        }

        private void SetOverlay(int pixel, Rgba color)
        {
            overlay ??= new Rgba[PixelCount];
            if (overlay[pixel].A == 0)
            {
                overlayCount++;
            }
            overlay[pixel] = color;
        }

        private static byte CombineShades(byte first, byte second)
        {
            if (first == byte.MaxValue)
            {
                return second;
            }
            if (second == byte.MaxValue)
            {
                return first;
            }
            return (byte)((first * second + 127) / 255);
        }

        private void DrawLine(Line line)
        {
            long dx = Math.Abs((long)line.X1 - line.X0);
            long dy = Math.Abs((long)line.Y1 - line.Y0);
            if (dx == 0 && dy == 0)
            {
                Write(line.X0, line.Y0, line.Color);
                return;
            }
            int directionX =
                line.X0 < line.X1 ? 1
                : line.X0 > line.X1 ? -1
                : 0;
            int directionY =
                line.Y0 < line.Y1 ? 1
                : line.Y0 > line.Y1 ? -1
                : 0;
            bool isHorizontal = dx >= dy;
            int majorStart = isHorizontal ? line.X0 : line.Y0;
            int minorStart = isHorizontal ? line.Y0 : line.X0;
            int majorDirection = isHorizontal ? directionX : directionY;
            int minorDirection = isHorizontal ? directionY : directionX;
            long majorDelta = isHorizontal ? dx : dy;
            long minorDelta = isHorizontal ? dy : dx;
            long majorLimit = isHorizontal ? Width : Height;
            long minorLimit = isHorizontal ? Height : Width;
            if (
                !ClipMajorRange(
                    majorStart,
                    majorDirection,
                    majorDelta,
                    majorLimit,
                    out long first,
                    out long last
                )
            )
            {
                return;
            }
            long initialError = majorDelta / 2;
            if (minorDirection == 0)
            {
                if (minorStart < 0 || minorStart >= minorLimit)
                {
                    return;
                }
            }
            else
            {
                long GetCoordinateAt(long iteration)
                {
                    (long count, _) = AdvanceBresenham(
                        iteration,
                        majorDelta,
                        minorDelta,
                        initialError
                    );
                    long coordinate = minorStart + (long)minorDirection * count;
                    return minorDirection < 0 ? -coordinate : coordinate;
                }
                long firstTarget = minorDirection < 0 ? 1 - minorLimit : 0;
                long endTarget = minorDirection < 0 ? 1 : minorLimit;
                first = FindPartitionPoint(first, last, firstTarget, GetCoordinateAt);
                if (first > last)
                {
                    return;
                }
                last = FindPartitionPoint(first, last, endTarget, GetCoordinateAt) - 1;
                if (first > last)
                {
                    return;
                }
            }
            (long minorCount, long error) = AdvanceBresenham(
                first,
                majorDelta,
                minorDelta,
                initialError
            );
            int major = (int)(majorStart + (long)majorDirection * first);
            int minor = (int)(minorStart + (long)minorDirection * minorCount);
            for (long iteration = first; iteration <= last; iteration++)
            {
                if (isHorizontal)
                {
                    Write(major, minor, line.Color);
                }
                else
                {
                    Write(minor, major, line.Color);
                }
                major += majorDirection;
                error -= minorDelta;
                if (error < 0)
                {
                    minor += minorDirection;
                    error += majorDelta;
                }
            }
        }

        private static bool ClipMajorRange(
            int start,
            int direction,
            long delta,
            long limit,
            out long first,
            out long last
        )
        {
            first = 0;
            last = 0;
            if (direction > 0)
            {
                first = Math.Max(-(long)start, 0);
                last = Math.Min(limit - 1 - (long)start, delta);
            }
            else if (direction < 0)
            {
                first = Math.Max((long)start - limit + 1, 0);
                last = Math.Min(start, delta);
            }
            else if (start < 0 || start >= limit)
            {
                return false;
            }
            return first <= last;
        }

        private static long FindPartitionPoint(
            long first,
            long last,
            long target,
            Func<long, long> coordinate
        )
        {
            long end = last + 1;
            while (first < end)
            {
                long middle = first + (end - first) / 2;
                if (coordinate(middle) >= target)
                {
                    end = middle;
                }
                else
                {
                    first = middle + 1;
                }
            }
            return first;
        }

        /// <summary>Compute minor advances and error from ceil((iteration * minorDelta - error) / majorDelta).</summary>
        private static (long Count, long Error) AdvanceBresenham(
            long iteration,
            long majorDelta,
            long minorDelta,
            long initialError
        )
        {
            (long quotient, long remainder) = DivideProduct(iteration, minorDelta, majorDelta);
            long extra = remainder > initialError ? 1 : 0;
            long count = quotient + extra;
            long error = initialError + extra * majorDelta - remainder;
            return (count, error);
        }

        /// <summary>Compute value * factor / divisor without overflowing the product.</summary>
        private static (long Quotient, long Remainder) DivideProduct(
            long value,
            long factor,
            long divisor
        )
        {
            long quotient = 0;
            long addendQuotient = value / divisor;
            long addend = value % divisor;
            long bits = factor;
            long remainder = 0;
            while (bits != 0)
            {
                if ((bits & 1) != 0)
                {
                    quotient += addendQuotient;
                    remainder += addend;
                    if (remainder >= divisor)
                    {
                        remainder -= divisor;
                        quotient++;
                    }
                }
                bits >>= 1;
                if (bits != 0)
                {
                    addendQuotient *= 2;
                    addend *= 2;
                    if (addend >= divisor)
                    {
                        addend -= divisor;
                        addendQuotient++;
                    }
                }
            }
            return (quotient, remainder);
        }

        private static int SaturatingAdd(int value, int offset)
        {
            long sum = (long)value + offset;
            return sum > int.MaxValue ? int.MaxValue
                : sum < int.MinValue ? int.MinValue
                : (int)sum;
        }

        private static int ScaleOffset(long offset, long source, long target)
        {
            ulong value = (ulong)offset * (ulong)source / (ulong)Math.Max(target, 1);
            return value > int.MaxValue ? int.MaxValue : (int)value;
        }
    }
}
