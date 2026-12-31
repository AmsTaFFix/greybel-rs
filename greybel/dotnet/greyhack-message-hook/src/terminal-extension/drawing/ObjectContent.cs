using System.Collections.Generic;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// What an object draws, in its own coordinates (scene pixels) or, in a <c>Level</c> scene, in world coordinates
    /// (world units); immutable.
    /// </summary>
    public abstract class ObjectContent
    {
        /// <summary>A kind name for failure messages.</summary>
        public abstract string Kind { get; }

        /// <summary>
        /// Triangles of its shape: a polygon of n points n - 2, a segment 2, an outline 2 per side; a wall's segments
        /// and a plane's split fan with the fade distance <paramref name="fade"/> (world units, 0 without a fade), a
        /// billboard and a background 2.
        /// </summary>
        public virtual long GetTriangleCount(double fade)
        {
            return 0;
        }

        public virtual long GetMemory()
        {
            return 0;
        }

        public virtual bool TryGetImage(out uint image)
        {
            image = 0;
            return false;
        }

        /// <summary>A sprite, shape, segment, text or tile map: an object of a <c>Flat</c> scene or of a screen layer.</summary>
        public virtual bool IsFlat => false;

        /// <summary>
        /// The pixel of <paramref name="source"/> at an object's position: <paramref name="pivot"/> with
        /// <paramref name="hasPivot"/>, else the image's <paramref name="imagePivot"/> (pixels from the image's top left)
        /// while it has one.
        /// </summary>
        protected static Point FollowPivot(
            Area source,
            Point pivot,
            bool hasPivot,
            Point imagePivot
        )
        {
            return hasPivot || imagePivot == null
                ? pivot
                : new Point(imagePivot.X - source.X, imagePivot.Y - source.Y);
        }
    }

    public sealed class SpriteContent : ObjectContent
    {
        public readonly uint Image;
        public readonly Area Source;
        public readonly Point Pivot;
        public readonly bool HasPivot;

        public SpriteContent(uint image, Area source, Point pivot, bool hasPivot)
        {
            Image = image;
            Source = source;
            Pivot = pivot;
            HasPivot = hasPivot;
        }

        public override string Kind => "sprite";

        public override bool IsFlat => true;

        public Point GetPivot(Point imagePivot)
        {
            return FollowPivot(Source, Pivot, HasPivot, imagePivot);
        }

        public override bool TryGetImage(out uint image)
        {
            image = Image;
            return true;
        }
    }

    /// <summary>
    /// A rectangle, circle or polygon: a convex polygon filled with <see cref="Fill"/> and, with
    /// <see cref="OutlineWidth"/> above 0, an outline of that width inside its edge.
    /// </summary>
    public sealed class ShapeContent : ObjectContent
    {
        public readonly Point[] Points;
        public readonly Rgba Fill;
        public readonly Rgba Outline;
        public readonly double OutlineWidth;

        public ShapeContent(Point[] points, Rgba fill, Rgba outline, double outlineWidth)
        {
            Points = points;
            Fill = fill;
            Outline = outline;
            OutlineWidth = outlineWidth;
        }

        public override string Kind => "shape";

        public override bool IsFlat => true;

        public override long GetTriangleCount(double fade)
        {
            return Points.Length - 2 + (OutlineWidth > 0 ? Points.Length * 2 : 0);
        }
    }

    public sealed class SegmentContent : ObjectContent
    {
        public readonly Point Start;
        public readonly Point End;
        public readonly Rgba Color;
        public readonly double Width;

        public SegmentContent(Point start, Point end, Rgba color, double width)
        {
            Start = start;
            End = end;
            Color = color;
            Width = width;
        }

        public override string Kind => "segment";

        public override bool IsFlat => true;

        public override long GetTriangleCount(double fade)
        {
            return 2;
        }
    }

    public sealed class TextContent : ObjectContent
    {
        public readonly string Text;
        public readonly uint Size;
        public readonly Rgba Color;

        /// <summary>Each pixel drawn in full where the smoothed text covers at least half of it, else not at all.</summary>
        public readonly bool IsSharp;

        public TextContent(string text, uint size, Rgba color, bool isSharp)
        {
            Text = text;
            Size = size;
            Color = color;
            IsSharp = isSharp;
        }

        public override string Kind => "text";

        public override bool IsFlat => true;
    }

    public sealed class TilemapContent : ObjectContent
    {
        public readonly uint Image;
        public readonly uint TileWidth;
        public readonly uint TileHeight;
        public readonly uint Columns;
        public readonly uint Rows;
        public readonly ushort[] Tiles;

        public TilemapContent(
            uint image,
            uint tileWidth,
            uint tileHeight,
            uint columns,
            uint rows,
            ushort[] tiles
        )
        {
            Image = image;
            TileWidth = tileWidth;
            TileHeight = tileHeight;
            Columns = columns;
            Rows = rows;
            Tiles = tiles;
        }

        public override string Kind => "tile map";

        public override bool IsFlat => true;

        public override long GetMemory()
        {
            return Tiles.Length * 2L;
        }

        public override bool TryGetImage(out uint image)
        {
            image = Image;
            return true;
        }

        public TilemapContent ReplaceTiles(Area area, IReadOnlyList<ushort> tiles)
        {
            var result = (ushort[])Tiles.Clone();
            for (int index = 0; index < tiles.Count; index++)
            {
                long x = area.X + index % area.Width;
                long y = area.Y + index / area.Width;
                result[y * Columns + x] = tiles[index];
            }
            return new TilemapContent(Image, TileWidth, TileHeight, Columns, Rows, result);
        }
    }

    /// <summary>
    /// A vertical quad from map point <see cref="Start"/> to <see cref="End"/> between heights <see cref="Bottom"/>
    /// and <see cref="Top"/>, showing image <see cref="Image"/> from texel <see cref="U"/>, <see cref="V"/> at the
    /// start's top.
    /// </summary>
    public sealed class WallContent : ObjectContent
    {
        public readonly uint Image;
        public readonly Point Start;
        public readonly Point End;
        public readonly double Bottom;
        public readonly double Top;
        public readonly double U;
        public readonly double V;

        public WallContent(
            uint image,
            Point start,
            Point end,
            double bottom,
            double top,
            double u,
            double v
        )
        {
            Image = image;
            Start = start;
            End = end;
            Bottom = bottom;
            Top = top;
            U = u;
            V = v;
        }

        public override string Kind => "wall";

        public override long GetTriangleCount(double fade)
        {
            long count = LevelGeometry.CountSegments(Start, End, fade);
            return count > long.MaxValue / 2 ? long.MaxValue : count * 2;
        }

        public override bool TryGetImage(out uint image)
        {
            image = Image;
            return true;
        }
    }

    /// <summary>A convex polygon of map points at height <see cref="Z"/>, showing image <see cref="Image"/> with texel <see cref="U"/>, <see cref="V"/> at map point 0, 0.</summary>
    public sealed class PlaneContent : ObjectContent
    {
        public readonly uint Image;
        public readonly Point[] Points;
        public readonly double Z;
        public readonly double U;
        public readonly double V;

        public PlaneContent(uint image, Point[] points, double z, double u, double v)
        {
            Image = image;
            Points = points;
            Z = z;
            U = u;
            V = v;
        }

        public override string Kind => "plane";

        public override long GetTriangleCount(double fade)
        {
            return LevelGeometry.CountPlaneTriangles(Points, fade);
        }

        public override bool TryGetImage(out uint image)
        {
            image = Image;
            return true;
        }
    }

    /// <summary>
    /// <see cref="Source"/> of image <see cref="Image"/> facing the camera, its pixel <see cref="Pivot"/> at the
    /// object's map position and height <see cref="Z"/>; the object's scale gives the world units per texel.
    /// </summary>
    public sealed class BillboardContent : ObjectContent
    {
        public readonly uint Image;
        public readonly Area Source;
        public readonly Point Pivot;
        public readonly bool HasPivot;
        public readonly double Z;

        public BillboardContent(uint image, Area source, Point pivot, bool hasPivot, double z)
        {
            Image = image;
            Source = source;
            Pivot = pivot;
            HasPivot = hasPivot;
            Z = z;
        }

        public override string Kind => "billboard";

        public Point GetPivot(Point imagePivot)
        {
            return FollowPivot(Source, Pivot, HasPivot, imagePivot);
        }

        public override long GetTriangleCount(double fade)
        {
            return 2;
        }

        public override bool TryGetImage(out uint image)
        {
            image = Image;
            return true;
        }
    }

    /// <summary>Image <see cref="Image"/> behind everything, <see cref="TurnWidth"/> texels per turn of the camera, its top row at scene row <see cref="Top"/>.</summary>
    public sealed class BackgroundContent : ObjectContent
    {
        public readonly uint Image;
        public readonly uint TurnWidth;
        public readonly double Top;

        public BackgroundContent(uint image, uint turnWidth, double top)
        {
            Image = image;
            TurnWidth = turnWidth;
            Top = top;
        }

        public override string Kind => "background";

        public override long GetTriangleCount(double fade)
        {
            return 2;
        }

        public override bool TryGetImage(out uint image)
        {
            image = Image;
            return true;
        }
    }

    /// <summary>
    /// <see cref="Triangles"/> of <see cref="Vertices"/> (world units and texels) showing image
    /// <see cref="Image"/>, at height <see cref="Z"/>, turned by <see cref="Pitch"/> and <see cref="Roll"/>; the
    /// object's position, rotation (its yaw) and scale place the mesh in the world. The arrays are shared by the copies a move makes.
    /// </summary>
    public sealed class MeshContent : ObjectContent
    {
        /// <summary>Bytes of a vertex and of a triangle, as the memory limit counts them.</summary>
        public const long VertexMemory = 20;
        public const long TriangleMemory = 12;

        public readonly uint Image;
        public readonly MeshVertex[] Vertices;
        public readonly MeshTriangle[] Triangles;
        public readonly double Z;
        public readonly double Pitch;
        public readonly double Roll;

        public MeshContent(
            uint image,
            MeshVertex[] vertices,
            MeshTriangle[] triangles,
            double z,
            double pitch,
            double roll
        )
        {
            Image = image;
            Vertices = vertices;
            Triangles = triangles;
            Z = z;
            Pitch = pitch;
            Roll = roll;
        }

        public override string Kind => "mesh";

        public override long GetTriangleCount(double fade)
        {
            return Triangles.Length;
        }

        public override long GetMemory()
        {
            return Vertices.Length * VertexMemory + Triangles.Length * TriangleMemory;
        }

        public override bool TryGetImage(out uint image)
        {
            image = Image;
            return true;
        }

        public MeshContent Turn(double z, double pitch, double roll)
        {
            return new MeshContent(Image, Vertices, Triangles, z, pitch, roll);
        }
    }
}
