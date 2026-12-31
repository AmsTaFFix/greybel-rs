using System;
using System.Collections.Generic;
using System.Diagnostics;
using TMPro;
using Unity.Collections;
using Unity.Collections.LowLevel.Unsafe;
using UnityEngine;
using UnityEngine.Rendering;
using Object = UnityEngine.Object;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// Draws a terminal's <see cref="SceneFrame"/> with Unity into a point-filtered <see cref="RenderTexture"/> of the
    /// scene's size. A <c>Flat</c> scene: a disabled orthographic camera rendered by hand, objects as meshes with the
    /// built-in <c>Sprites/Default</c> shader (texture times vertex color times the tint, alpha-blended, no depth) and
    /// texts as TextMesh Pro texts in the terminal's font. Objects sit in a slice of world space far along z that only
    /// this view's camera sees, and are drawn by <c>sortingOrder</c>, the frame's drawing order. Camera-layer objects
    /// sit on <see cref="Layer"/>, moved by their scroll factors times the camera's movement from the scene's center;
    /// the flash follows them. A <c>Level</c> or <c>Space</c> scene: <see cref="LevelView"/>. Then the screen layer, on
    /// <see cref="ScreenLayer"/>: a <c>Flat</c> scene's screen-layer objects or a level's 2D objects, drawn by the same
    /// camera at the scene's center. At most one render per Unity frame.
    /// </summary>
    public sealed class SceneView : IDisposable
    {
        /// <summary>A layer that neither the game's code nor its scenes use (it names 0 to 11 and uses 21 and 23).</summary>
        public const int Layer = 30;

        /// <summary>Unused by the game; rendered after the camera layer.</summary>
        public const int ScreenLayer = 31;

        /// <summary>
        /// Multiplies a sharp text's distance-field gradient through the shader's <c>_ScaleX</c> and <c>_ScaleY</c>, so
        /// its alpha is 0 or 1 except within 1/16384 of a pixel of the edge where smoothed text has alpha 0.5.
        /// </summary>
        private const float SharpScale = 16384f;

        /// <summary>Beyond the game cameras' far planes.</summary>
        private const float Depth = 100000f;

        /// <summary>World units between slices; a camera sees 0.5 to 1.5 units ahead of it.</summary>
        private const float SliceSpacing = 4f;

        private static readonly List<int> SlicePool = new List<int>();
        private static int sliceCount;
        private static Shader shader;
        private static readonly int MainTexture = Shader.PropertyToID("_MainTex");
        private static readonly int TintColor = Shader.PropertyToID("_Color");

        private readonly int slice;
        private readonly GameObject owner;
        private readonly Camera camera;
        private readonly Material material;
        private readonly TMP_FontAsset font;
        private readonly Material sharpTextMaterial;
        private FlashView flashView;
        private CommandBuffer flashBuffer;
        private readonly MaterialPropertyBlock properties = new MaterialPropertyBlock();
        private readonly Dictionary<uint, ObjectEntry> entries =
            new Dictionary<uint, ObjectEntry>();
        private readonly Dictionary<uint, TextureEntry> textures =
            new Dictionary<uint, TextureEntry>();
        private readonly HashSet<uint> visibleIds = new HashSet<uint>();
        private readonly List<uint> removals = new List<uint>();
        private RenderTexture target;
        private LevelView levelView;
        private SceneFrame latestFrame;
        private SceneFrame textureFrame;
        private int lastRenderFrame = -1;

        public SceneView(TMP_FontAsset font)
        {
            this.font = font;
            if (SlicePool.Count > 0)
            {
                slice = SlicePool[SlicePool.Count - 1];
                SlicePool.RemoveAt(SlicePool.Count - 1);
            }
            else
            {
                slice = sliceCount++;
            }
            owner = new GameObject("GreybelScene" + slice) { layer = Layer };
            Object.DontDestroyOnLoad(owner);
            owner.transform.position = new Vector3(0f, 0f, Depth + slice * SliceSpacing);
            var cameraOwner = new GameObject("Camera", typeof(Camera)) { layer = Layer };
            cameraOwner.transform.SetParent(owner.transform, false);
            camera = cameraOwner.GetComponent<Camera>();
            camera.enabled = false;
            camera.orthographic = true;
            camera.nearClipPlane = 0.5f;
            camera.farClipPlane = 1.5f;
            camera.clearFlags = CameraClearFlags.SolidColor;
            camera.cullingMask = 1 << Layer;
            camera.useOcclusionCulling = false;
            camera.allowHDR = false;
            camera.allowMSAA = false;
            shader ??= Shader.Find("Sprites/Default");
            material = new Material(shader);
            if (font != null)
            {
                sharpTextMaterial = new Material(font.material);
                sharpTextMaterial.SetFloat("_ScaleX", SharpScale);
                sharpTextMaterial.SetFloat("_ScaleY", SharpScale);
            }
        }

        public long RenderMicroseconds { get; private set; }

        public RenderTexture GetTexture()
        {
            return target;
        }

        /// <summary>At most one render per Unity frame.</summary>
        public void Show(SceneFrame frame)
        {
            latestFrame = frame;
            if (lastRenderFrame != Time.frameCount)
            {
                RenderNextFrame();
            }
        }

        public void RenderNextFrame()
        {
            if (latestFrame == null || ReferenceEquals(latestFrame, textureFrame))
            {
                return;
            }
            long start = Stopwatch.GetTimestamp();
            SceneFrame frame = latestFrame;
            PrepareTarget(frame);
            UploadTextures(frame);
            if (frame.Kind != SceneKind.Flat)
            {
                levelView ??= new LevelView();
                levelView.Render(frame, target, FindTexture);
                // The view's depths would hide the screen layer.
                RenderScreenLayer(frame, PlaceObjects(frame), CameraClearFlags.Depth);
            }
            else
            {
                levelView?.Dispose();
                levelView = null;
                int screenCount = PlaceObjects(frame);
                PlaceCamera(frame, frame.Camera);
                camera.cullingMask = 1 << Layer;
                camera.clearFlags = CameraClearFlags.SolidColor;
                camera.Render();
                DrawFlash(frame);
                RenderScreenLayer(frame, screenCount, CameraClearFlags.Nothing);
            }
            textureFrame = frame;
            lastRenderFrame = Time.frameCount;
            RenderMicroseconds =
                (Stopwatch.GetTimestamp() - start) * 1000000L / Stopwatch.Frequency;
        }

        public void Dispose()
        {
            foreach (ObjectEntry entry in entries.Values)
            {
                entry.Dispose();
            }
            entries.Clear();
            levelView?.Dispose();
            levelView = null;
            flashView?.Dispose();
            flashBuffer?.Release();
            foreach (TextureEntry texture in textures.Values)
            {
                Object.Destroy(texture.Texture);
            }
            textures.Clear();
            if (target != null)
            {
                target.Release();
                Object.Destroy(target);
                target = null;
            }
            Object.Destroy(material);
            if (sharpTextMaterial != null)
            {
                Object.Destroy(sharpTextMaterial);
            }
            if (owner != null)
            {
                Object.Destroy(owner);
            }
            SlicePool.Add(slice);
        }

        private void PrepareTarget(SceneFrame frame)
        {
            int width = (int)frame.Area.Width;
            int height = (int)frame.Area.Height;
            // A level's walls and planes are depth-tested.
            int depth = frame.Kind != SceneKind.Flat ? 24 : 0;
            if (
                target != null
                && target.width == width
                && target.height == height
                && target.depth == depth
            )
            {
                return;
            }
            if (target != null)
            {
                target.Release();
                Object.Destroy(target);
            }
            target = new RenderTexture(
                width,
                height,
                depth,
                RenderTextureFormat.ARGB32,
                RenderTextureReadWrite.sRGB
            )
            {
                filterMode = FilterMode.Point,
                wrapMode = TextureWrapMode.Clamp,
                antiAliasing = 1,
                useMipMap = false,
            };
            target.Create();
            camera.targetTexture = target;
        }

        private void UploadTextures(SceneFrame frame)
        {
            // Walls, planes and backgrounds repeat their images.
            TextureWrapMode wrapMode =
                frame.Kind != SceneKind.Flat ? TextureWrapMode.Repeat : TextureWrapMode.Clamp;
            foreach (KeyValuePair<uint, FrameImage> pair in frame.Images)
            {
                FrameImage image = pair.Value;
                textures.TryGetValue(pair.Key, out TextureEntry entry);
                if (entry != null)
                {
                    entry.Texture.wrapMode = wrapMode;
                }
                if (entry != null && entry.Version == image.Version)
                {
                    // An image that changed often and then stayed the same: its texture drops its CPU copy.
                    if (!image.IsDynamic && entry.Texture.isReadable)
                    {
                        entry.Texture.Apply(false, true);
                    }
                    continue;
                }
                // A texture without its CPU copy takes no new pixels: a still image's change gets a new texture.
                if (
                    entry == null
                    || entry.Texture.width != image.Width
                    || entry.Texture.height != image.Height
                    || !entry.Texture.isReadable
                )
                {
                    if (entry != null)
                    {
                        Object.Destroy(entry.Texture);
                    }
                    entry = new TextureEntry(
                        new Texture2D(image.Width, image.Height, TextureFormat.RGBA32, false, false)
                        {
                            filterMode = FilterMode.Point,
                            wrapMode = wrapMode,
                        }
                    );
                    textures[pair.Key] = entry;
                }
                WritePixels(entry.Texture, image);
                // A still image ends with its pixels only on the GPU; one drawn every frame retains its CPU copy to write into.
                entry.Texture.Apply(false, !image.IsDynamic);
                entry.Version = image.Version;
            }
            removals.Clear();
            foreach (uint id in textures.Keys)
            {
                if (!frame.Images.ContainsKey(id))
                {
                    removals.Add(id);
                }
            }
            foreach (uint id in removals)
            {
                Object.Destroy(textures[id].Texture);
                textures.Remove(id);
            }
        }

        private static unsafe void WritePixels(Texture2D texture, FrameImage image)
        {
            NativeArray<Rgba> pixels = texture.GetPixelData<Rgba>(0);
            if (pixels.Length != image.Width * image.Height)
            {
                throw new InvalidOperationException(
                    $"a {image.Width} × {image.Height} texture has {pixels.Length} pixels"
                );
            }
            image.WriteColors((Rgba*)NativeArrayUnsafeUtility.GetUnsafePtr(pixels));
        }

        private void RenderScreenLayer(
            SceneFrame frame,
            int screenCount,
            CameraClearFlags clearFlags
        )
        {
            if (screenCount == 0)
            {
                return;
            }
            PlaceCamera(frame, new SceneCamera(frame.Area.Width / 2.0, frame.Area.Height / 2.0, 1));
            camera.cullingMask = 1 << ScreenLayer;
            camera.clearFlags = clearFlags;
            camera.Render();
        }

        private void DrawFlash(SceneFrame frame)
        {
            if (frame.Level.Flash.A == 0)
            {
                return;
            }
            flashView ??= new FlashView();
            flashBuffer ??= new CommandBuffer { name = "GreybelFlash" };
            flashBuffer.Clear();
            flashBuffer.SetRenderTarget(target);
            flashView.Draw(flashBuffer, frame);
            Graphics.ExecuteCommandBuffer(flashBuffer);
        }

        private int PlaceObjects(SceneFrame frame)
        {
            int screenCount = 0;
            double cameraX = frame.Camera.X - frame.Area.Width / 2.0;
            double cameraY = frame.Camera.Y - frame.Area.Height / 2.0;
            visibleIds.Clear();
            for (int index = 0; index < frame.Objects.Count; index++)
            {
                FrameObject item = frame.Objects[index];
                if (!item.Object.Content.IsFlat)
                {
                    continue;
                }
                visibleIds.Add(item.Id);
                if (!entries.TryGetValue(item.Id, out ObjectEntry entry))
                {
                    entry = new ObjectEntry(owner.transform, item.Id);
                    entries.Add(item.Id, entry);
                }
                SceneObject sceneObject = item.Object;
                Texture texture = FindTexture(sceneObject.Content);
                Point imagePivot =
                    sceneObject.Content is SpriteContent sprite
                    && frame.Images.TryGetValue(sprite.Image, out FrameImage spriteImage)
                        ? spriteImage.Pivot
                        : null;
                if (
                    !ReferenceEquals(entry.Content, sceneObject.Content)
                    || !ReferenceEquals(entry.ImagePivot, imagePivot)
                )
                {
                    entry.Build(sceneObject.Content, font, sharpTextMaterial, frame.Images);
                    entry.ImagePivot = imagePivot;
                }
                bool isScreen = frame.Kind != SceneKind.Flat || sceneObject.IsScreen;
                // A camera-layer object moves by its scroll factor of the camera's movement.
                double scrollOffsetX = isScreen ? 0 : (1 - sceneObject.ScrollX) * cameraX;
                double scrollOffsetY = isScreen ? 0 : (1 - sceneObject.ScrollY) * cameraY;
                if (
                    !ReferenceEquals(entry.Source, sceneObject)
                    || !ReferenceEquals(entry.Texture, texture)
                    || entry.ScrollOffsetX != scrollOffsetX
                    || entry.ScrollOffsetY != scrollOffsetY
                )
                {
                    entry.Place(sceneObject, scrollOffsetX, scrollOffsetY);
                    if (entry.Text != null)
                    {
                        entry.Text.color = Multiply(
                            ((TextContent)sceneObject.Content).Color,
                            sceneObject.Tint
                        );
                    }
                    else
                    {
                        properties.Clear();
                        properties.SetTexture(
                            MainTexture,
                            texture != null ? texture : Texture2D.whiteTexture
                        );
                        properties.SetColor(TintColor, ToColor(sceneObject.Tint));
                        entry.Renderer.SetPropertyBlock(properties);
                        entry.Renderer.sharedMaterial = material;
                    }
                    entry.Source = sceneObject;
                    entry.Texture = texture;
                }
                entry.Renderer.sortingOrder = index;
                entry.SetLayer(isScreen ? ScreenLayer : Layer);
                if (isScreen)
                {
                    screenCount++;
                }
            }
            removals.Clear();
            foreach (uint id in entries.Keys)
            {
                if (!visibleIds.Contains(id))
                {
                    removals.Add(id);
                }
            }
            foreach (uint id in removals)
            {
                entries[id].Dispose();
                entries.Remove(id);
            }
            return screenCount;
        }

        private Texture FindTexture(uint image)
        {
            return textures.TryGetValue(image, out TextureEntry entry) ? entry.Texture : null;
        }

        private Texture FindTexture(ObjectContent content)
        {
            return
                content.TryGetImage(out uint image)
                && textures.TryGetValue(image, out TextureEntry entry)
                ? entry.Texture
                : null;
        }

        private void PlaceCamera(SceneFrame frame, SceneCamera sceneCamera)
        {
            float zoom = (float)sceneCamera.Zoom;
            camera.orthographicSize = frame.Area.Height / 2f / zoom;
            camera.aspect = (float)frame.Area.Width / frame.Area.Height;
            camera.transform.localPosition = new Vector3(
                (float)sceneCamera.X,
                (float)-sceneCamera.Y,
                -1f
            );
            camera.backgroundColor = ToColor(frame.Background);
        }

        private static Color32 ToColor(Rgba color)
        {
            return new Color32(color.R, color.G, color.B, color.A);
        }

        /// <summary>8-bit channel multiplication with rounding.</summary>
        private static Color32 Multiply(Rgba color, Rgba tint)
        {
            return new Color32(
                (byte)((color.R * tint.R + 127) / 255),
                (byte)((color.G * tint.G + 127) / 255),
                (byte)((color.B * tint.B + 127) / 255),
                (byte)((color.A * tint.A + 127) / 255)
            );
        }

        private sealed class TextureEntry
        {
            public readonly Texture2D Texture;
            public long Version = -1;

            public TextureEntry(Texture2D texture)
            {
                Texture = texture;
            }
        }

        private sealed class ObjectEntry
        {
            private readonly GameObject owner;
            private readonly Transform transform;
            private Mesh mesh;
            public ObjectContent Content;

            public Point ImagePivot;
            public SceneObject Source;

            public double ScrollOffsetX;
            public double ScrollOffsetY;
            public Texture Texture;
            public Renderer Renderer;
            public TextMeshPro Text;

            public ObjectEntry(Transform parent, uint id)
            {
                // A rect transform from the start, which a text needs.
                owner = new GameObject("Object" + id, typeof(RectTransform)) { layer = Layer };
                transform = owner.transform;
                transform.SetParent(parent, false);
            }

            public void Build(
                ObjectContent content,
                TMP_FontAsset font,
                Material sharpTextMaterial,
                IReadOnlyDictionary<uint, FrameImage> images
            )
            {
                Content = content;
                Source = null;
                if (content is TextContent text)
                {
                    BuildText(text, font, sharpTextMaterial);
                    return;
                }
                if (Text != null || Renderer == null)
                {
                    ClearComponents();
                    owner.AddComponent<MeshFilter>();
                    Renderer = owner.AddComponent<MeshRenderer>();
                    Renderer.shadowCastingMode = ShadowCastingMode.Off;
                    Renderer.receiveShadows = false;
                }
                if (mesh == null)
                {
                    mesh = new Mesh();
                    mesh.MarkDynamic();
                    owner.GetComponent<MeshFilter>().sharedMesh = mesh;
                }
                new MeshBuilder(content, images).Fill(mesh);
            }

            public void Place(SceneObject sceneObject, double scrollOffsetX, double scrollOffsetY)
            {
                ScrollOffsetX = scrollOffsetX;
                ScrollOffsetY = scrollOffsetY;
                transform.localPosition = new Vector3(
                    (float)(sceneObject.X + scrollOffsetX),
                    (float)-(sceneObject.Y + scrollOffsetY),
                    0f
                );
                transform.localRotation = Quaternion.Euler(0f, 0f, (float)-sceneObject.Rotation);
                transform.localScale = new Vector3(
                    (float)sceneObject.ScaleX,
                    (float)sceneObject.ScaleY,
                    1f
                );
            }

            public void SetLayer(int layer)
            {
                if (owner.layer == layer)
                {
                    return;
                }
                foreach (Transform part in owner.GetComponentsInChildren<Transform>(true))
                {
                    part.gameObject.layer = layer;
                }
            }

            public void Dispose()
            {
                if (mesh != null)
                {
                    Object.Destroy(mesh);
                }
                // Destroy waits for the frame's end, after the camera renders in this frame.
                owner.SetActive(false);
                Object.Destroy(owner);
            }

            private void BuildText(
                TextContent content,
                TMP_FontAsset font,
                Material sharpTextMaterial
            )
            {
                if (Text == null)
                {
                    ClearComponents();
                    Text = owner.AddComponent<TextMeshPro>();
                    Text.font = font;
                    Text.isOrthographic = true;
                    Text.enableWordWrapping = false;
                    Text.richText = false;
                    Text.overflowMode = TextOverflowModes.Overflow;
                    Text.alignment = TextAlignmentOptions.TopLeft;
                    Text.margin = Vector4.zero;
                    Text.rectTransform.pivot = new Vector2(0f, 1f);
                    Text.rectTransform.sizeDelta = new Vector2(100000f, 1000f);
                    Renderer = Text.renderer;
                    Renderer.shadowCastingMode = ShadowCastingMode.Off;
                }
                Material textMaterial =
                    content.IsSharp && sharpTextMaterial != null
                        ? sharpTextMaterial
                        : font.material;
                if (Text.fontSharedMaterial != textMaterial)
                {
                    Text.fontSharedMaterial = textMaterial;
                }
                Text.fontSize = content.Size;
                Text.text = content.Text;
                Text.ForceMeshUpdate();
            }

            private void ClearComponents()
            {
                if (Text != null)
                {
                    Object.DestroyImmediate(Text);
                    Text = null;
                }
                MeshRenderer meshRenderer = owner.GetComponent<MeshRenderer>();
                if (meshRenderer != null)
                {
                    Object.DestroyImmediate(meshRenderer);
                }
                MeshFilter filter = owner.GetComponent<MeshFilter>();
                if (filter != null)
                {
                    Object.DestroyImmediate(filter);
                }
                if (mesh != null)
                {
                    Object.Destroy(mesh);
                    mesh = null;
                }
                Renderer = null;
            }
        }
    }
}
