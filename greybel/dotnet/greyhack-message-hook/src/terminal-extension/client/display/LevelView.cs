using System;
using System.Collections.Generic;
using UnityEngine;
using UnityEngine.Rendering;
using Object = UnityEngine.Object;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// Draws a <c>Level</c> or <c>Space</c> <see cref="SceneFrame"/> into a render texture with a depth buffer, as the
    /// Rust <c>LevelRender</c> does: one command buffer executed at once, so no game object exists that a game camera
    /// could see. Backgrounds first; walls, planes and meshes with the built-in <c>Unlit/Texture</c> shader (writing
    /// depth, alpha forced opaque), then the same triangles in black with <c>Sprites/Default</c> and vertex alpha
    /// 1 - light, which pass the depth test on their equal depth. The walls and planes of one image are one mesh, so a
    /// level costs two draws per image rather than two per object; billboards from the farthest to the nearest with
    /// <c>Sprites/Default</c>, depth-tested without writing depth; the flash with <see cref="FlashView"/>. Map point
    /// x, y at height z is Unity's (x, z, -y).
    /// </summary>
    public sealed class LevelView : IDisposable
    {
        /// <summary>World units ahead of the camera it starts and stops seeing.</summary>
        public const float Near = 1f;
        public const float Far = 131072f;

        private static readonly int MainTexture = Shader.PropertyToID("_MainTex");
        private static readonly int TintColor = Shader.PropertyToID("_Color");
        private static readonly int FogParameters = Shader.PropertyToID("unity_FogParams");

        private readonly CommandBuffer buffer = new CommandBuffer { name = "GreybelLevel" };
        private readonly Material surfaceMaterial;
        private readonly Material spriteMaterial;
        private readonly MaterialPropertyBlock properties = new MaterialPropertyBlock();

        /// <summary>The walls and planes of each image, merged into one mesh per image.</summary>
        private readonly Dictionary<uint, SurfaceGroup> surfaces =
            new Dictionary<uint, SurfaceGroup>();
        private readonly Dictionary<uint, List<SceneObject>> surfaceMembers =
            new Dictionary<uint, List<SceneObject>>();
        private readonly Dictionary<uint, MeshEntry> meshes = new Dictionary<uint, MeshEntry>();
        private readonly List<FrameObject> meshObjects = new List<FrameObject>();
        private readonly Dictionary<uint, QuadEntry> quads = new Dictionary<uint, QuadEntry>();
        private readonly HashSet<uint> visibleIds = new HashSet<uint>();
        private readonly List<uint> removals = new List<uint>();
        private readonly List<(float Depth, int Index, FrameObject Entry)> billboards =
            new List<(float, int, FrameObject)>();
        private readonly FlashView flash = new FlashView();

        public LevelView()
        {
            surfaceMaterial = new Material(Shader.Find("Unlit/Texture"));
            spriteMaterial = new Material(Shader.Find("Sprites/Default"));
        }

        /// <summary>Draws <paramref name="frame"/> into <paramref name="target"/>, whose textures <paramref name="findTexture"/> finds by image id.</summary>
        public void Render(SceneFrame frame, RenderTexture target, Func<uint, Texture> findTexture)
        {
            var view = new LevelProjection(frame);
            buffer.Clear();
            buffer.SetRenderTarget(target);
            buffer.ClearRenderTarget(true, true, ToColor(frame.Background));
            buffer.SetViewProjectionMatrices(
                Matrix4x4.identity,
                Matrix4x4.Ortho(0f, frame.Area.Width, frame.Area.Height, 0f, -1f, 1f)
            );
            visibleIds.Clear();
            billboards.Clear();
            meshObjects.Clear();
            foreach (List<SceneObject> members in surfaceMembers.Values)
            {
                members.Clear();
            }
            for (int index = 0; index < frame.Objects.Count; index++)
            {
                FrameObject entry = frame.Objects[index];
                visibleIds.Add(entry.Id);
                switch (entry.Object.Content)
                {
                    case BackgroundContent background:
                        DrawBackground(entry.Id, background, frame, view, findTexture);
                        break;
                    case BillboardContent billboard:
                        float depth = view.FindDepth(
                            (float)entry.Object.X,
                            (float)entry.Object.Y,
                            (float)billboard.Z
                        );
                        billboards.Add((depth, index, entry));
                        break;
                    case WallContent wall:
                        FindMembers(wall.Image).Add(entry.Object);
                        break;
                    case PlaneContent plane:
                        FindMembers(plane.Image).Add(entry.Object);
                        break;
                    case MeshContent _:
                        meshObjects.Add(entry);
                        break;
                }
            }
            buffer.SetViewProjectionMatrices(view.ViewMatrix, view.ProjectionMatrix);
            PrepareSurfaces(frame, view, findTexture);
            for (int pass = 0; pass < 2; pass++)
            {
                foreach (KeyValuePair<uint, SurfaceGroup> pair in surfaces)
                {
                    if (pair.Value.HasTriangles())
                    {
                        DrawSurface(pair.Value.Mesh, findTexture(pair.Key), pass);
                    }
                }
                foreach (FrameObject entry in meshObjects)
                {
                    if (meshes.TryGetValue(entry.Id, out MeshEntry mesh))
                    {
                        DrawSurface(mesh.Mesh, mesh.Texture, pass);
                    }
                }
            }
            billboards.Sort(
                (first, second) =>
                    first.Depth != second.Depth
                        ? second.Depth.CompareTo(first.Depth)
                        : first.Index.CompareTo(second.Index)
            );
            foreach ((float depth, int _, FrameObject entry) in billboards)
            {
                DrawBillboard(entry, depth, frame, view, findTexture);
            }
            flash.Draw(buffer, frame);
            RemoveAbsent();
            Vector4 fog = Shader.GetGlobalVector(FogParameters);
            // Factor 1 in every fog mode, so a scene's fog settings never reach the level.
            Shader.SetGlobalVector(FogParameters, new Vector4(0f, 0f, 0f, 1f));
            Graphics.ExecuteCommandBuffer(buffer);
            Shader.SetGlobalVector(FogParameters, fog);
        }

        public void Dispose()
        {
            foreach (SurfaceGroup group in surfaces.Values)
            {
                group.Dispose();
            }
            surfaces.Clear();
            foreach (MeshEntry entry in meshes.Values)
            {
                entry.Dispose();
            }
            meshes.Clear();
            foreach (QuadEntry entry in quads.Values)
            {
                entry.Dispose();
            }
            quads.Clear();
            flash.Dispose();
            buffer.Release();
            Object.Destroy(surfaceMaterial);
            Object.Destroy(spriteMaterial);
        }

        private void DrawBackground(
            uint id,
            BackgroundContent background,
            SceneFrame frame,
            LevelProjection view,
            Func<uint, Texture> findTexture
        )
        {
            Texture texture = findTexture(background.Image);
            if (
                texture == null
                || !frame.Images.TryGetValue(background.Image, out FrameImage image)
            )
            {
                return;
            }
            QuadEntry quad = FindQuad(id);
            float top = (float)background.Top + view.Horizon;
            float center = background.TurnWidth * view.AngleTurns;
            float spread = background.TurnWidth * view.FieldOfViewTurns / 2f;
            quad.SetRectangle(
                0f,
                top,
                frame.Area.Width,
                top + image.Height,
                (center - spread) / image.Width,
                (center + spread) / image.Width
            );
            properties.Clear();
            properties.SetTexture(MainTexture, texture);
            properties.SetColor(TintColor, Color.white);
            buffer.DrawMesh(quad.Mesh, Matrix4x4.identity, spriteMaterial, 0, 0, properties);
        }

        private void PrepareSurfaces(
            SceneFrame frame,
            LevelProjection view,
            Func<uint, Texture> findTexture
        )
        {
            foreach (KeyValuePair<uint, List<SceneObject>> pair in surfaceMembers)
            {
                if (
                    pair.Value.Count == 0
                    || !frame.Images.TryGetValue(pair.Key, out FrameImage image)
                )
                {
                    continue;
                }
                if (!surfaces.TryGetValue(pair.Key, out SurfaceGroup group))
                {
                    group = new SurfaceGroup();
                    surfaces.Add(pair.Key, group);
                }
                group.Update(pair.Value, frame.Level.FadeDistance, image);
                group.Shade(view);
            }
            removals.Clear();
            foreach (uint image in surfaces.Keys)
            {
                if (
                    !surfaceMembers.TryGetValue(image, out List<SceneObject> members)
                    || members.Count == 0
                )
                {
                    removals.Add(image);
                }
            }
            foreach (uint image in removals)
            {
                surfaces[image].Dispose();
                surfaces.Remove(image);
            }
            foreach (FrameObject entry in meshObjects)
            {
                var content = (MeshContent)entry.Object.Content;
                if (!frame.Images.TryGetValue(content.Image, out FrameImage image))
                {
                    continue;
                }
                if (!meshes.TryGetValue(entry.Id, out MeshEntry mesh))
                {
                    mesh = new MeshEntry();
                    meshes.Add(entry.Id, mesh);
                }
                mesh.Update(entry.Object, image);
                mesh.Texture = findTexture(content.Image);
                mesh.Shade(view);
            }
        }

        private List<SceneObject> FindMembers(uint image)
        {
            if (!surfaceMembers.TryGetValue(image, out List<SceneObject> members))
            {
                members = new List<SceneObject>();
                surfaceMembers.Add(image, members);
            }
            return members;
        }

        /// <summary>Draws a mesh's textured triangles (<paramref name="pass"/> 0) or its shade (1).</summary>
        private void DrawSurface(Mesh mesh, Texture texture, int pass)
        {
            if (texture == null)
            {
                return;
            }
            properties.Clear();
            if (pass == 0)
            {
                properties.SetTexture(MainTexture, texture);
                buffer.DrawMesh(mesh, Matrix4x4.identity, surfaceMaterial, 0, 0, properties);
                return;
            }
            properties.SetTexture(MainTexture, Texture2D.whiteTexture);
            properties.SetColor(TintColor, Color.white);
            buffer.DrawMesh(mesh, Matrix4x4.identity, spriteMaterial, 1, 0, properties);
        }

        private void DrawBillboard(
            FrameObject entry,
            float depth,
            SceneFrame frame,
            LevelProjection view,
            Func<uint, Texture> findTexture
        )
        {
            var billboard = (BillboardContent)entry.Object.Content;
            Texture texture = findTexture(billboard.Image);
            if (texture == null || !frame.Images.TryGetValue(billboard.Image, out FrameImage image))
            {
                return;
            }
            SceneObject source = entry.Object;
            QuadEntry quad = FindQuad(entry.Id);
            quad.SetBillboard(billboard, source, view, image);
            byte gray = LevelProjection.ToByte(255f * view.FindLight(source.Light, depth));
            Rgba tint = source.Tint;
            properties.Clear();
            properties.SetTexture(MainTexture, texture);
            properties.SetColor(
                TintColor,
                new Color32(
                    LevelProjection.Multiply(gray, tint.R),
                    LevelProjection.Multiply(gray, tint.G),
                    LevelProjection.Multiply(gray, tint.B),
                    tint.A
                )
            );
            buffer.DrawMesh(quad.Mesh, Matrix4x4.identity, spriteMaterial, 0, 0, properties);
        }

        private QuadEntry FindQuad(uint id)
        {
            if (!quads.TryGetValue(id, out QuadEntry quad))
            {
                quad = new QuadEntry();
                quads.Add(id, quad);
            }
            return quad;
        }

        private void RemoveAbsent()
        {
            removals.Clear();
            foreach (uint id in meshes.Keys)
            {
                if (!visibleIds.Contains(id))
                {
                    removals.Add(id);
                }
            }
            foreach (uint id in removals)
            {
                meshes[id].Dispose();
                meshes.Remove(id);
            }
            removals.Clear();
            foreach (uint id in quads.Keys)
            {
                if (!visibleIds.Contains(id))
                {
                    removals.Add(id);
                }
            }
            foreach (uint id in removals)
            {
                quads[id].Dispose();
                quads.Remove(id);
            }
        }

        private static Color32 ToColor(Rgba color)
        {
            return new Color32(color.R, color.G, color.B, color.A);
        }

        /// <summary>
        /// Triangles of walls, planes or a mesh: submesh 0 with both windings for <c>Unlit/Texture</c>, which culls back
        /// faces; submesh 1 with one winding for the shade, whose shader culls none. Each vertex has its object's light
        /// level; the shade's vertex colors follow the camera, the fade and the lights.
        /// </summary>
        private abstract class MeshBuffer
        {
            public readonly Mesh Mesh = new Mesh();
            protected readonly List<Vector3> vertices = new List<Vector3>();
            protected readonly List<byte> lights = new List<byte>();
            private readonly List<Vector2> coordinates = new List<Vector2>();
            private readonly List<int> faces = new List<int>();
            private readonly List<int> shades = new List<int>();
            private readonly List<Color32> colors = new List<Color32>();
            private LevelSettings shadeLevel;
            protected bool hasVertexShade;

            protected MeshBuffer()
            {
                Mesh.MarkDynamic();
            }

            public bool HasTriangles()
            {
                return shades.Count > 0;
            }

            /// <summary>Sets each vertex's alpha to 1 - its light, unless the camera, the fade and the lights are unchanged.</summary>
            public void Shade(LevelProjection view)
            {
                if (hasVertexShade && view.HasSameLight(shadeLevel))
                {
                    return;
                }
                colors.Clear();
                for (int index = 0; index < vertices.Count; index++)
                {
                    Vector3 vertex = vertices[index];
                    float depth = view.FindDepth(vertex.x, -vertex.z, vertex.y);
                    colors.Add(new Color32(0, 0, 0, view.FindShade(lights[index], depth)));
                }
                Mesh.SetColors(colors);
                shadeLevel = view.Settings;
                hasVertexShade = true;
            }

            public void Dispose()
            {
                Object.Destroy(Mesh);
            }

            protected void Clear()
            {
                vertices.Clear();
                coordinates.Clear();
                faces.Clear();
                shades.Clear();
                lights.Clear();
                hasVertexShade = false;
            }

            /// <summary>A corner at map point x, y and height z (world units), its texel scaled to <paramref name="image"/>'s size.</summary>
            protected void AddVertex(LevelVertex vertex, FrameImage image, byte light)
            {
                vertices.Add(new Vector3(vertex.X, vertex.Z, -vertex.Y));
                coordinates.Add(new Vector2(vertex.U / image.Width, vertex.V / image.Height));
                lights.Add(light);
            }

            protected void AddTriangle(int first, int second, int third)
            {
                faces.Add(first);
                faces.Add(second);
                faces.Add(third);
                faces.Add(first);
                faces.Add(third);
                faces.Add(second);
                shades.Add(first);
                shades.Add(second);
                shades.Add(third);
            }

            protected void Apply()
            {
                Mesh.Clear();
                Mesh.indexFormat =
                    vertices.Count > ushort.MaxValue ? IndexFormat.UInt32 : IndexFormat.UInt16;
                Mesh.subMeshCount = 2;
                Mesh.SetVertices(vertices);
                Mesh.SetUVs(0, coordinates);
                Mesh.SetTriangles(faces, 0, false);
                Mesh.SetTriangles(shades, 1, false);
                Mesh.RecalculateBounds();
            }
        }

        /// <summary>
        /// The walls and planes of one image as one mesh, so they cost one draw per pass: built again when one of them,
        /// the fade or the image's size changes, shaded again when a light changes.
        /// </summary>
        private sealed class SurfaceGroup : MeshBuffer
        {
            private readonly List<ObjectContent> contents = new List<ObjectContent>();
            private readonly List<byte> memberLights = new List<byte>();
            private readonly List<int> starts = new List<int>();
            private double fade;
            private int imageWidth;
            private int imageHeight;

            public void Update(List<SceneObject> members, double fadeDistance, FrameImage image)
            {
                if (IsBuilt(members, fadeDistance, image))
                {
                    UpdateLights(members);
                    return;
                }
                Clear();
                contents.Clear();
                memberLights.Clear();
                starts.Clear();
                fade = fadeDistance;
                imageWidth = image.Width;
                imageHeight = image.Height;
                foreach (SceneObject member in members)
                {
                    List<LevelVertex> corners = member.Content is WallContent wall
                        ? LevelGeometry.SplitWall(wall, fadeDistance)
                        : LevelGeometry.SplitPlane((PlaneContent)member.Content, fadeDistance);
                    int start = vertices.Count;
                    contents.Add(member.Content);
                    memberLights.Add(member.Light);
                    starts.Add(start);
                    foreach (LevelVertex corner in corners)
                    {
                        AddVertex(corner, image, member.Light);
                    }
                    for (int index = start; index + 2 < vertices.Count; index += 3)
                    {
                        AddTriangle(index, index + 1, index + 2);
                    }
                }
                Apply();
            }

            private bool IsBuilt(List<SceneObject> members, double fadeDistance, FrameImage image)
            {
                if (
                    members.Count != contents.Count
                    || fadeDistance != fade
                    || image.Width != imageWidth
                    || image.Height != imageHeight
                )
                {
                    return false;
                }
                for (int index = 0; index < members.Count; index++)
                {
                    if (!ReferenceEquals(members[index].Content, contents[index]))
                    {
                        return false;
                    }
                }
                return true;
            }

            private void UpdateLights(List<SceneObject> members)
            {
                for (int index = 0; index < members.Count; index++)
                {
                    byte light = members[index].Light;
                    if (light == memberLights[index])
                    {
                        continue;
                    }
                    memberLights[index] = light;
                    int end = index + 1 < starts.Count ? starts[index + 1] : vertices.Count;
                    for (int vertex = starts[index]; vertex < end; vertex++)
                    {
                        lights[vertex] = light;
                    }
                    hasVertexShade = false;
                }
            }
        }

        /// <summary>A mesh in world coordinates, placed again when it moves or its content changes.</summary>
        private sealed class MeshEntry : MeshBuffer
        {
            public Texture Texture;
            private SceneObject source;
            private int imageWidth;
            private int imageHeight;

            public void Update(SceneObject sceneObject, FrameImage image)
            {
                if (
                    source != null
                    && ReferenceEquals(source.Content, sceneObject.Content)
                    && source.X == sceneObject.X
                    && source.Y == sceneObject.Y
                    && source.Rotation == sceneObject.Rotation
                    && source.ScaleX == sceneObject.ScaleX
                    && image.Width == imageWidth
                    && image.Height == imageHeight
                )
                {
                    if (source.Light != sceneObject.Light)
                    {
                        for (int index = 0; index < lights.Count; index++)
                        {
                            lights[index] = sceneObject.Light;
                        }
                        hasVertexShade = false;
                    }
                    source = sceneObject;
                    return;
                }
                source = sceneObject;
                imageWidth = image.Width;
                imageHeight = image.Height;
                Clear();
                var content = (MeshContent)sceneObject.Content;
                foreach (LevelVertex vertex in LevelGeometry.PlaceMesh(content, sceneObject))
                {
                    AddVertex(vertex, image, sceneObject.Light);
                }
                foreach (MeshTriangle triangle in content.Triangles)
                {
                    AddTriangle((int)triangle.A, (int)triangle.B, (int)triangle.C);
                }
                Apply();
            }
        }

        private sealed class QuadEntry
        {
            public readonly Mesh Mesh = new Mesh();
            private readonly Vector3[] corners = new Vector3[4];
            private readonly Vector2[] coordinates = new Vector2[4];
            private bool hasTriangles;

            public QuadEntry()
            {
                Mesh.MarkDynamic();
            }

            /// <summary>Scene pixels <paramref name="left"/>, <paramref name="top"/> to <paramref name="right"/>, <paramref name="bottom"/>, texture u from <paramref name="leftU"/> to <paramref name="rightU"/> and v from 0 to 1.</summary>
            public void SetRectangle(
                float left,
                float top,
                float right,
                float bottom,
                float leftU,
                float rightU
            )
            {
                corners[0] = new Vector3(left, top, 0f);
                corners[1] = new Vector3(right, top, 0f);
                corners[2] = new Vector3(right, bottom, 0f);
                corners[3] = new Vector3(left, bottom, 0f);
                coordinates[0] = new Vector2(leftU, 0f);
                coordinates[1] = new Vector2(rightU, 0f);
                coordinates[2] = new Vector2(rightU, 1f);
                coordinates[3] = new Vector2(leftU, 1f);
                Apply();
            }

            /// <summary>The billboard's quad facing the camera: its source's texels, the pivot at its position.</summary>
            public void SetBillboard(
                BillboardContent billboard,
                SceneObject source,
                LevelProjection view,
                FrameImage image
            )
            {
                float x = (float)source.X;
                float y = (float)source.Y;
                float z = (float)billboard.Z;
                float scaleX = (float)source.ScaleX;
                float scaleY = (float)source.ScaleY;
                Point pivot = billboard.GetPivot(image.Pivot);
                float pivotX = (float)pivot.X;
                float pivotY = (float)pivot.Y;
                Area area = billboard.Source;
                for (int corner = 0; corner < 4; corner++)
                {
                    float column = corner == 1 || corner == 2 ? area.Width : 0f;
                    float row = corner >= 2 ? area.Height : 0f;
                    float across = (column - pivotX) * scaleX;
                    float down = (row - pivotY) * scaleY;
                    corners[corner] = new Vector3(
                        x + view.RightX * across,
                        z - down,
                        -(y + view.RightY * across)
                    );
                    coordinates[corner] = new Vector2(
                        (area.X + column) / image.Width,
                        (area.Y + row) / image.Height
                    );
                }
                Apply();
            }

            public void Dispose()
            {
                Object.Destroy(Mesh);
            }

            private void Apply()
            {
                Mesh.vertices = corners;
                Mesh.uv = coordinates;
                if (!hasTriangles)
                {
                    Mesh.triangles = new[] { 0, 1, 2, 0, 2, 3 };
                    hasTriangles = true;
                }
                Mesh.RecalculateBounds();
            }
        }
    }

    /// <summary>
    /// The camera of a <c>Level</c> or <c>Space</c> frame and its light arithmetic, as the Rust <c>LevelView</c>
    /// computes them in 32-bit floats: depth along the camera's direction, light falling linearly with depth to the
    /// fade's level.
    /// </summary>
    public readonly struct LevelProjection
    {
        public readonly LevelSettings Settings;
        public readonly float EyeX;
        public readonly float EyeY;
        public readonly float EyeZ;
        public readonly float ForwardX;
        public readonly float ForwardY;
        public readonly float RightX;
        public readonly float RightY;
        public readonly float ForwardZ;

        /// <summary>Horizon offset in scene pixels from pitch and camera shift.</summary>
        public readonly float Horizon;

        /// <summary>The camera's angle in turns, 0 to 1.</summary>
        public readonly float AngleTurns;
        public readonly float FieldOfViewTurns;
        public readonly Matrix4x4 ViewMatrix;
        public readonly Matrix4x4 ProjectionMatrix;

        public LevelProjection(SceneFrame frame)
        {
            Settings = frame.Level;
            LevelCamera camera = frame.Level.Camera;
            float angle = LevelGeometry.ToRadians(camera.Angle);
            float pitch = LevelGeometry.ToRadians(camera.Pitch);
            float fieldOfView = LevelGeometry.ToRadians(camera.FieldOfView);
            float sin = Mathf.Sin(angle);
            float cos = Mathf.Cos(angle);
            float pitchSin = Mathf.Sin(pitch);
            float pitchCos = Mathf.Cos(pitch);
            EyeX = (float)camera.X;
            EyeY = (float)camera.Y;
            EyeZ = (float)camera.Z;
            ForwardX = cos * pitchCos;
            ForwardY = sin * pitchCos;
            ForwardZ = pitchSin;
            RightX = -sin;
            RightY = cos;
            float shift = (float)camera.Shift;
            Horizon =
                frame.Area.Width / 2f / Mathf.Tan(fieldOfView / 2f) * Mathf.Tan(pitch) + shift;
            double turns = camera.Angle / 360.0;
            AngleTurns = (float)(turns - Math.Floor(turns));
            FieldOfViewTurns = (float)(camera.FieldOfView / 360.0);
            float aspect = (float)frame.Area.Width / frame.Area.Height;
            float vertical = 2f * Mathf.Atan(Mathf.Tan(fieldOfView / 2f) / aspect) * Mathf.Rad2Deg;
            var eye = new Vector3(EyeX, EyeZ, -EyeY);
            Quaternion rotation = Quaternion.LookRotation(
                new Vector3(ForwardX, ForwardZ, -ForwardY),
                new Vector3(-cos * pitchSin, pitchCos, sin * pitchSin)
            );
            ViewMatrix =
                Matrix4x4.Scale(new Vector3(1f, 1f, -1f))
                * Matrix4x4.TRS(eye, rotation, Vector3.one).inverse;
            Matrix4x4 projection = Matrix4x4.Perspective(
                vertical,
                aspect,
                LevelView.Near,
                LevelView.Far
            );
            // An off-centre projection: clip y gains m12 times the view z, which is -w, so the picture moves down by
            // shift scene pixels of the 2 clip units per scene height.
            projection.m12 = 2f * shift / frame.Area.Height;
            ProjectionMatrix = projection;
        }

        public bool HasSameLight(LevelSettings other)
        {
            return Settings.Camera.X == other.Camera.X
                && Settings.Camera.Y == other.Camera.Y
                && Settings.Camera.Z == other.Camera.Z
                && Settings.Camera.Angle == other.Camera.Angle
                && Settings.Camera.Pitch == other.Camera.Pitch
                && Settings.FadeDistance == other.FadeDistance
                && Settings.FadeLevel == other.FadeLevel;
        }

        /// <summary>The depth of map point <paramref name="x"/>, <paramref name="y"/> at height <paramref name="z"/> (world units): its distance along the camera's direction.</summary>
        public float FindDepth(float x, float y, float z)
        {
            return (x - EyeX) * ForwardX + (y - EyeY) * ForwardY + (z - EyeZ) * ForwardZ;
        }

        /// <summary>The light, 0 to 1, of an object of light level <paramref name="light"/> at depth <paramref name="depth"/>.</summary>
        public float FindLight(byte light, float depth)
        {
            float level = light / 255f;
            if (Settings.FadeDistance == 0)
            {
                return level;
            }
            float distance = (float)Settings.FadeDistance;
            float darkest = Settings.FadeLevel / 255f;
            return level * (1f - (1f - darkest) * Mathf.Clamp01(depth / distance));
        }

        /// <summary>The alpha, 0 to 255, of the black drawn over a vertex of light level <paramref name="light"/> at depth <paramref name="depth"/>.</summary>
        public byte FindShade(byte light, float depth)
        {
            return ToByte(255f * (1f - FindLight(light, depth)));
        }

        /// <summary><paramref name="value"/> times <paramref name="factor"/> / 255, rounded.</summary>
        public static byte Multiply(byte value, byte factor)
        {
            return ToByte(value * (float)factor / 255f);
        }

        /// <summary>Rounded half away from zero and clamped to 0 to 255, as Rust's <c>f32::round</c>.</summary>
        public static byte ToByte(float value)
        {
            return (byte)
                Math.Max(0f, Math.Min(255f, MathF.Round(value, MidpointRounding.AwayFromZero)));
        }
    }
}
