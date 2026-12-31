using System.Collections.Generic;
using UnityEngine;
using UnityEngine.Rendering;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// The mesh of a sprite, shape, segment or tile map in its own coordinates: one unit per scene pixel, y up, the
    /// texture's row 0 at the image's top. Shapes carry their colors as vertex colors, which Unity passes to the
    /// shader unconverted, so they are made linear when the game renders in linear color space.
    /// </summary>
    public sealed class MeshBuilder
    {
        private readonly ObjectContent content;
        private readonly IReadOnlyDictionary<uint, FrameImage> images;
        private readonly List<Vector3> vertices = new List<Vector3>();
        private readonly List<Vector2> coordinates = new List<Vector2>();
        private readonly List<Color> colors = new List<Color>();
        private readonly List<int> triangles = new List<int>();

        public MeshBuilder(ObjectContent content, IReadOnlyDictionary<uint, FrameImage> images)
        {
            this.content = content;
            this.images = images;
        }

        public void Fill(Mesh mesh)
        {
            switch (content)
            {
                case SpriteContent sprite:
                    AddSprite(sprite);
                    break;
                case ShapeContent shape:
                    AddShape(shape);
                    break;
                case SegmentContent segment:
                    AddPolygon(
                        ShapeGeometry.CreateSegment(segment.Start, segment.End, segment.Width),
                        segment.Color
                    );
                    break;
                case TilemapContent map:
                    AddTiles(map);
                    break;
            }
            mesh.Clear();
            mesh.indexFormat =
                vertices.Count > ushort.MaxValue ? IndexFormat.UInt32 : IndexFormat.UInt16;
            mesh.SetVertices(vertices);
            mesh.SetUVs(0, coordinates);
            mesh.SetColors(colors);
            mesh.SetTriangles(triangles, 0);
            mesh.RecalculateBounds();
        }

        private void AddSprite(SpriteContent sprite)
        {
            if (!images.TryGetValue(sprite.Image, out FrameImage image))
            {
                return;
            }
            Point pivot = sprite.GetPivot(image.Pivot);
            float left = (float)-pivot.X;
            float top = (float)-pivot.Y;
            AddQuad(left, top, sprite.Source.Width, sprite.Source.Height, sprite.Source, image);
        }

        private void AddTiles(TilemapContent map)
        {
            if (!images.TryGetValue(map.Image, out FrameImage image))
            {
                return;
            }
            uint perRow = (uint)image.Width / map.TileWidth;
            uint count = perRow * ((uint)image.Height / map.TileHeight);
            for (int index = 0; index < map.Tiles.Length; index++)
            {
                uint tile = map.Tiles[index];
                if (tile == 0 || tile > count)
                {
                    continue;
                }
                uint cell = tile - 1;
                var source = new Area(
                    (int)(cell % perRow * map.TileWidth),
                    (int)(cell / perRow * map.TileHeight),
                    map.TileWidth,
                    map.TileHeight
                );
                AddQuad(
                    index % map.Columns * map.TileWidth,
                    index / map.Columns * map.TileHeight,
                    map.TileWidth,
                    map.TileHeight,
                    source,
                    image
                );
            }
        }

        /// <summary>A rectangle at <paramref name="left"/>, <paramref name="top"/> (scene pixels, y down) showing <paramref name="source"/>.</summary>
        private void AddQuad(
            float left,
            float top,
            float width,
            float height,
            Area source,
            FrameImage image
        )
        {
            float u0 = (float)source.X / image.Width;
            float u1 = (float)(source.X + source.Width) / image.Width;
            float v0 = (float)source.Y / image.Height;
            float v1 = (float)(source.Y + source.Height) / image.Height;
            int start = vertices.Count;
            vertices.Add(new Vector3(left, -top, 0f));
            vertices.Add(new Vector3(left + width, -top, 0f));
            vertices.Add(new Vector3(left + width, -(top + height), 0f));
            vertices.Add(new Vector3(left, -(top + height), 0f));
            coordinates.Add(new Vector2(u0, v0));
            coordinates.Add(new Vector2(u1, v0));
            coordinates.Add(new Vector2(u1, v1));
            coordinates.Add(new Vector2(u0, v1));
            for (int corner = 0; corner < 4; corner++)
            {
                colors.Add(Color.white);
            }
            triangles.AddRange(new[] { start, start + 1, start + 2, start, start + 2, start + 3 });
        }

        private void AddShape(ShapeContent shape)
        {
            List<double[]> polygon = ShapeGeometry.CreatePolygon(shape.Points);
            if (polygon.Count < 3)
            {
                return;
            }
            if (shape.OutlineWidth == 0)
            {
                AddPolygon(polygon, shape.Fill);
                return;
            }
            List<double[]> inner = ShapeGeometry.Inset(polygon, shape.OutlineWidth);
            if (inner == null)
            {
                AddPolygon(polygon, shape.Outline);
                return;
            }
            AddPolygon(inner, shape.Fill);
            for (int index = 0; index < polygon.Count; index++)
            {
                int next = (index + 1) % polygon.Count;
                int start = vertices.Count;
                AddPoint(polygon[index], shape.Outline);
                AddPoint(polygon[next], shape.Outline);
                AddPoint(inner[next], shape.Outline);
                AddPoint(inner[index], shape.Outline);
                triangles.AddRange(
                    new[] { start, start + 1, start + 2, start, start + 2, start + 3 }
                );
            }
        }

        private void AddPolygon(List<double[]> polygon, Rgba color)
        {
            int start = vertices.Count;
            foreach (double[] point in polygon)
            {
                AddPoint(point, color);
            }
            for (int index = 1; index + 1 < polygon.Count; index++)
            {
                triangles.AddRange(new[] { start, start + index, start + index + 1 });
            }
        }

        private void AddPoint(double[] point, Rgba color)
        {
            vertices.Add(new Vector3((float)point[0], (float)-point[1], 0f));
            coordinates.Add(Vector2.zero);
            Color value = new Color32(color.R, color.G, color.B, color.A);
            colors.Add(
                QualitySettings.activeColorSpace == ColorSpace.Linear ? value.linear : value
            );
        }
    }
}
