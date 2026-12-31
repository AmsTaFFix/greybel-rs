using System;
using System.Collections.Generic;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// The triangles of a <c>Level</c> scene's walls and planes, split so no edge is longer than an eighth of the fade
    /// distance, since light is computed per vertex. Mirrors the Rust <c>LevelGeometry</c>, with the same counts and
    /// the same float arithmetic.
    /// </summary>
    public static class LevelGeometry
    {
        /// <summary>More segments than the triangle limit allows, where counting stops.</summary>
        public const double SegmentLimit = 20001;

        /// <summary>
        /// The segments the edge from <paramref name="start"/> to <paramref name="end"/> splits into: the fewest whose
        /// length is at most <paramref name="fade"/> / 8, 1 without a fade. A square root, a division and a ceiling,
        /// each exact in IEEE 754, so Rust counts alike.
        /// </summary>
        public static long CountSegments(Point start, Point end, double fade)
        {
            if (fade == 0)
            {
                return 1;
            }
            double dx = end.X - start.X;
            double dy = end.Y - start.Y;
            double length = Math.Sqrt(dx * dx + dy * dy);
            double count = Math.Ceiling(length / (fade / 8.0));
            return (long)Math.Min(Math.Max(count, 1.0), SegmentLimit);
        }

        public static long CountPlaneTriangles(IReadOnlyList<Point> points, double fade)
        {
            long count = 0;
            for (int index = 1; index + 1 < points.Count; index++)
            {
                long split = CountTriangleSegments(
                    points[0],
                    points[index],
                    points[index + 1],
                    fade
                );
                count = Add(count, Multiply(split, split));
            }
            return count;
        }

        public static List<LevelVertex> SplitWall(WallContent wall, double fade)
        {
            long count = CountSegments(wall.Start, wall.End, fade);
            float x0 = (float)wall.Start.X;
            float y0 = (float)wall.Start.Y;
            float x1 = (float)wall.End.X;
            float y1 = (float)wall.End.Y;
            float length = (float)Math.Sqrt((x1 - x0) * (x1 - x0) + (y1 - y0) * (y1 - y0));
            float bottom = (float)wall.Bottom;
            float top = (float)wall.Top;
            float u = (float)wall.U;
            float v = (float)wall.V;
            var vertices = new List<LevelVertex>((int)Math.Min(count * 6, int.MaxValue));
            for (long index = 0; index < count; index++)
            {
                LevelVertex topLeft = CreateWallCorner(index, count, top, v);
                LevelVertex topRight = CreateWallCorner(index + 1, count, top, v);
                LevelVertex bottomLeft = CreateWallCorner(index, count, bottom, v + top - bottom);
                LevelVertex bottomRight = CreateWallCorner(
                    index + 1,
                    count,
                    bottom,
                    v + top - bottom
                );
                vertices.Add(topLeft);
                vertices.Add(bottomLeft);
                vertices.Add(bottomRight);
                vertices.Add(topLeft);
                vertices.Add(bottomRight);
                vertices.Add(topRight);
            }
            return vertices;

            LevelVertex CreateWallCorner(long step, long steps, float z, float row)
            {
                float share = (float)step / steps;
                return new LevelVertex(
                    x0 + (x1 - x0) * share,
                    y0 + (y1 - y0) * share,
                    z,
                    u + length * share,
                    row
                );
            }
        }

        public static List<LevelVertex> SplitPlane(PlaneContent plane, double fade)
        {
            float height = (float)plane.Z;
            float offsetU = (float)plane.U;
            float offsetV = (float)plane.V;
            var vertices = new List<LevelVertex>();
            IReadOnlyList<Point> points = plane.Points;
            for (int index = 1; index + 1 < points.Count; index++)
            {
                long count = CountTriangleSegments(
                    points[0],
                    points[index],
                    points[index + 1],
                    fade
                );
                float originX = (float)points[0].X;
                float originY = (float)points[0].Y;
                float alongX = (float)points[index].X;
                float alongY = (float)points[index].Y;
                float acrossX = (float)points[index + 1].X;
                float acrossY = (float)points[index + 1].Y;
                for (long stepAlong = 0; stepAlong < count; stepAlong++)
                {
                    for (long stepAcross = 0; stepAcross < count - stepAlong; stepAcross++)
                    {
                        vertices.Add(CreatePlaneCorner(stepAlong, stepAcross, count));
                        vertices.Add(CreatePlaneCorner(stepAlong + 1, stepAcross, count));
                        vertices.Add(CreatePlaneCorner(stepAlong, stepAcross + 1, count));
                        if (stepAlong + stepAcross + 1 < count)
                        {
                            vertices.Add(CreatePlaneCorner(stepAlong + 1, stepAcross, count));
                            vertices.Add(CreatePlaneCorner(stepAlong + 1, stepAcross + 1, count));
                            vertices.Add(CreatePlaneCorner(stepAlong, stepAcross + 1, count));
                        }
                    }
                }

                LevelVertex CreatePlaneCorner(long stepAlong, long stepAcross, long steps)
                {
                    float shareAlong = (float)stepAlong / steps;
                    float shareAcross = (float)stepAcross / steps;
                    float x =
                        originX
                        + (alongX - originX) * shareAlong
                        + (acrossX - originX) * shareAcross;
                    float y =
                        originY
                        + (alongY - originY) * shareAlong
                        + (acrossY - originY) * shareAcross;
                    return new LevelVertex(x, y, height, x + offsetU, y + offsetV);
                }
            }
            return vertices;
        }

        /// <summary>
        /// A mesh's vertices in world units: scaled by the object's scale, turned by the mesh's roll around x (+z toward
        /// +y), its pitch around y (+x toward +z) and the object's rotation as its yaw around z (+x toward +y), then moved
        /// to the object's position at the mesh's height.
        /// </summary>
        public static LevelVertex[] PlaceMesh(MeshContent mesh, SceneObject placement)
        {
            float scale = (float)placement.ScaleX;
            float yaw = ToRadians(placement.Rotation);
            float pitch = ToRadians(mesh.Pitch);
            float roll = ToRadians(mesh.Roll);
            float yawSin = (float)Math.Sin(yaw);
            float yawCos = (float)Math.Cos(yaw);
            float pitchSin = (float)Math.Sin(pitch);
            float pitchCos = (float)Math.Cos(pitch);
            float rollSin = (float)Math.Sin(roll);
            float rollCos = (float)Math.Cos(roll);
            float originX = (float)placement.X;
            float originY = (float)placement.Y;
            float originZ = (float)mesh.Z;
            var world = new LevelVertex[mesh.Vertices.Length];
            for (int index = 0; index < world.Length; index++)
            {
                MeshVertex vertex = mesh.Vertices[index];
                float x = (float)vertex.X * scale;
                float y = (float)vertex.Y * scale;
                float z = (float)vertex.Z * scale;
                float rollY = y * rollCos + z * rollSin;
                float rollZ = z * rollCos - y * rollSin;
                float pitchX = x * pitchCos - rollZ * pitchSin;
                float pitchZ = x * pitchSin + rollZ * pitchCos;
                float yawX = pitchX * yawCos - rollY * yawSin;
                float yawY = pitchX * yawSin + rollY * yawCos;
                world[index] = new LevelVertex(
                    yawX + originX,
                    yawY + originY,
                    pitchZ + originZ,
                    (float)vertex.U,
                    (float)vertex.V
                );
            }
            return world;
        }

        /// <summary><paramref name="degrees"/> in radians as a float, multiplied in double as Rust does.</summary>
        public static float ToRadians(double degrees)
        {
            return (float)(degrees * (Math.PI / 180.0));
        }

        private static long CountTriangleSegments(
            Point first,
            Point second,
            Point third,
            double fade
        )
        {
            return Math.Max(
                CountSegments(first, second, fade),
                Math.Max(CountSegments(second, third, fade), CountSegments(third, first, fade))
            );
        }

        private static long Add(long first, long second)
        {
            return first > long.MaxValue - second ? long.MaxValue : first + second;
        }

        private static long Multiply(long first, long second)
        {
            return first != 0 && second > long.MaxValue / first ? long.MaxValue : first * second;
        }
    }

    /// <summary>A corner of a wall or plane triangle: its position in world units (X and Y on the map, Z up) and its texel.</summary>
    public readonly struct LevelVertex
    {
        public readonly float X;
        public readonly float Y;
        public readonly float Z;
        public readonly float U;
        public readonly float V;

        public LevelVertex(float x, float y, float z, float u, float v)
        {
            X = x;
            Y = y;
            Z = z;
            U = u;
            V = v;
        }
    }
}
