using System;
using System.Collections.Generic;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// The points of shapes: the rectangles and circles of commands, the convexity check, and the outlines of their
    /// triangles in the object's own coordinates (scene pixels). Mirrors the Rust <c>ObjectContent</c> point
    /// functions and <c>ShapeGeometry</c>.
    /// </summary>
    public static class ShapeGeometry
    {
        /// <summary>Unit vectors of a circle's 32 points in 1/65,536, the first right of the center, then clockwise on screen, so every terminal places them alike without a sine.</summary>
        private static readonly int[] CircleVectors =
        {
            65536,
            0,
            64277,
            12785,
            60547,
            25080,
            54491,
            36410,
            46341,
            46341,
            36410,
            54491,
            25080,
            60547,
            12785,
            64277,
            0,
            65536,
            -12785,
            64277,
            -25080,
            60547,
            -36410,
            54491,
            -46341,
            46341,
            -54491,
            36410,
            -60547,
            25080,
            -64277,
            12785,
            -65536,
            0,
            -64277,
            -12785,
            -60547,
            -25080,
            -54491,
            -36410,
            -46341,
            -46341,
            -36410,
            -54491,
            -25080,
            -60547,
            -12785,
            -64277,
            0,
            -65536,
            12785,
            -64277,
            25080,
            -60547,
            36410,
            -54491,
            46341,
            -46341,
            54491,
            -36410,
            60547,
            -25080,
            64277,
            -12785,
        };

        public static Point[] CreateRectangle(ShapeArea area)
        {
            double right = area.X + area.Width;
            double bottom = area.Y + area.Height;
            return new[]
            {
                new Point(area.X, area.Y),
                new Point(right, area.Y),
                new Point(right, bottom),
                new Point(area.X, bottom),
            };
        }

        public static Point[] CreateCircle(Point center, double radius)
        {
            var points = new Point[CircleVectors.Length / 2];
            for (int index = 0; index < points.Length; index++)
            {
                points[index] = new Point(
                    center.X + radius * (CircleVectors[index * 2] / 65536.0),
                    center.Y + radius * (CircleVectors[index * 2 + 1] / 65536.0)
                );
            }
            return points;
        }

        /// <summary>
        /// Fails unless the points go once around a convex area larger than 0: every turn has the same direction, no
        /// edge turns back, and the edges' x and y directions change sign at most twice each.
        /// </summary>
        public static void CheckConvexity(IReadOnlyList<Point> points)
        {
            var edges = new List<(double X, double Y)>();
            for (int index = 0; index < points.Count; index++)
            {
                Point from = points[index];
                Point to = points[(index + 1) % points.Count];
                double x = to.X - from.X;
                double y = to.Y - from.Y;
                if (x != 0 || y != 0)
                {
                    edges.Add((x, y));
                }
            }
            if (edges.Count < 3)
            {
                throw new TerminalCommandException("the polygon isn't convex");
            }
            double direction = 0;
            for (int index = 0; index < edges.Count; index++)
            {
                (double x, double y) = edges[index];
                (double nextX, double nextY) = edges[(index + 1) % edges.Count];
                double cross = x * nextY - y * nextX;
                if (cross == 0 && x * nextX + y * nextY < 0)
                {
                    throw new TerminalCommandException("the polygon isn't convex");
                }
                if (cross != 0)
                {
                    if (direction != 0 && direction > 0 != cross > 0)
                    {
                        throw new TerminalCommandException("the polygon isn't convex");
                    }
                    direction = cross;
                }
            }
            if (
                direction == 0
                || CountSignChanges(edges, edge => edge.X) > 2
                || CountSignChanges(edges, edge => edge.Y) > 2
            )
            {
                throw new TerminalCommandException("the polygon isn't convex");
            }
        }

        public static List<double[]> CreatePolygon(IReadOnlyList<Point> points)
        {
            var polygon = new List<double[]>(points.Count);
            foreach (Point point in points)
            {
                if (
                    polygon.Count == 0
                    || polygon[polygon.Count - 1][0] != point.X
                    || polygon[polygon.Count - 1][1] != point.Y
                )
                {
                    polygon.Add(new double[] { point.X, point.Y });
                }
            }
            if (
                polygon.Count > 1
                && polygon[0][0] == polygon[polygon.Count - 1][0]
                && polygon[0][1] == polygon[polygon.Count - 1][1]
            )
            {
                polygon.RemoveAt(polygon.Count - 1);
            }
            return polygon;
        }

        /// <summary>
        /// The polygon <paramref name="width"/> inside <paramref name="polygon"/>, whose edges are that far from the
        /// polygon's edges, or null where the outline covers the entire polygon.
        /// </summary>
        public static List<double[]> Inset(List<double[]> polygon, double width)
        {
            double orientation = Math.Sign(GetArea(polygon));
            int count = polygon.Count;
            var normals = new double[count][];
            for (int index = 0; index < count; index++)
            {
                double[] point = polygon[index];
                double[] next = polygon[(index + 1) % count];
                double dx = next[0] - point[0];
                double dy = next[1] - point[1];
                double length = Math.Sqrt(dx * dx + dy * dy);
                normals[index] = new[] { -dy / length * orientation, dx / length * orientation };
            }
            var inner = new List<double[]>(count);
            for (int index = 0; index < count; index++)
            {
                double[] before = normals[(index + count - 1) % count];
                double[] after = normals[index];
                double factor = width / (1.0 + before[0] * after[0] + before[1] * after[1]);
                double[] point = polygon[index];
                inner.Add(
                    new[]
                    {
                        point[0] + (before[0] + after[0]) * factor,
                        point[1] + (before[1] + after[1]) * factor,
                    }
                );
            }
            return GetArea(inner) * orientation > 0.0 ? inner : null;
        }

        /// <summary>
        /// The rectangle <paramref name="width"/> wide around the line from <paramref name="start"/> to
        /// <paramref name="end"/>, reaching width / 2 past both points.
        /// </summary>
        public static List<double[]> CreateSegment(Point start, Point end, double width)
        {
            double dx = end.X - start.X;
            double dy = end.Y - start.Y;
            double length = Math.Sqrt(dx * dx + dy * dy);
            double half = width / 2.0;
            double alongX = length > 0.0 ? dx / length * half : half;
            double alongY = length > 0.0 ? dy / length * half : 0.0;
            double acrossX = -alongY;
            double acrossY = alongX;
            return new List<double[]>
            {
                new[] { start.X - alongX - acrossX, start.Y - alongY - acrossY },
                new[] { end.X + alongX - acrossX, end.Y + alongY - acrossY },
                new[] { end.X + alongX + acrossX, end.Y + alongY + acrossY },
                new[] { start.X - alongX + acrossX, start.Y - alongY + acrossY },
            };
        }

        private static double GetArea(List<double[]> polygon)
        {
            double area = 0;
            for (int index = 0; index < polygon.Count; index++)
            {
                double[] point = polygon[index];
                double[] next = polygon[(index + 1) % polygon.Count];
                area += point[0] * next[1] - next[0] * point[1];
            }
            return area;
        }

        private static int CountSignChanges(
            List<(double X, double Y)> edges,
            Func<(double X, double Y), double> component
        )
        {
            var signs = new List<bool>();
            foreach ((double X, double Y) edge in edges)
            {
                double value = component(edge);
                if (value != 0)
                {
                    signs.Add(value > 0);
                }
            }
            int changes = 0;
            for (int index = 0; index < signs.Count; index++)
            {
                if (signs[index] != signs[(index + 1) % signs.Count])
                {
                    changes++;
                }
            }
            return changes;
        }
    }
}
