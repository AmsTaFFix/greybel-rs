using System;
using System.Collections.Generic;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>Mirrors the Rust SceneModel, including its limits and failures.</summary>
    public sealed class SceneModel
    {
        public const int MemoryLimit = 64 * 1024 * 1024;
        public const int ObjectLimit = 4096;
        public const double ObjectScaleLimit = 64;
        public const double ScrollLimit = 64;
        public const int PaletteLimit = 4096;
        public const int PointLimit = 64;

        /// <summary>Scene pixels or world units.</summary>
        public const double PositionLimit = 65536;

        /// <summary>UI pixels per scene pixel.</summary>
        public const double ScaleLimit = 16;
        public const double ScaleMinimum = 1.0 / 256;

        /// <summary>Bytes per scene pixel.</summary>
        public const long ScenePixelMemory = 4;
        public const uint SizeLimit = 1024;
        public const int TextLimit = 256;
        public const uint TextSizeLimit = 128;
        public const uint TextSizeMinimum = 4;
        public const uint TileLimit = 256;
        public const long TriangleLimit = 20000;
        public const double FieldOfViewMinimum = 30;
        public const double FieldOfViewLimit = 120;
        public const uint TurnWidthLimit = 1 << 24;
        public const double PitchLimit = 85;
        public const int VertexLimit = 65536;

        private static readonly SceneKind[] FlatKinds = { SceneKind.Flat };
        private static readonly SceneKind[] WorldKinds = { SceneKind.Level, SceneKind.Space };
        private static readonly SceneKind[] SpaceKinds = { SceneKind.Space };
        private static readonly Placement Identity = new Placement(0, 0, 0, 1, 1);

        private readonly SortedDictionary<uint, SceneImage> images =
            new SortedDictionary<uint, SceneImage>();
        private PaletteShadeTable palette = PaletteShadeTable.Empty;
        private SceneState scene;
        private DockSide dock = DockSide.Top;
        private SceneFrame frame;
        private long showCount;

        private bool hasChange;

        public bool HasScene()
        {
            return scene != null;
        }

        public bool Apply(Command command)
        {
            SceneKind[] kinds = FindKinds(command);
            if (kinds != null)
            {
                SceneKind sceneKind = FindScene().Kind;
                if (Array.IndexOf(kinds, sceneKind) < 0)
                {
                    throw new TerminalCommandException(
                        $"{CommandBatch.GetName(command)} needs a {DescribeList(kinds)} scene; the scene is {Describe(sceneKind)}"
                    );
                }
            }
            bool hasVisualChange = ApplyCommand(command);
            if (DrawingCommandList.Contains(command) && !(command is Command.Show))
            {
                hasChange = true;
            }
            return hasVisualChange;
        }

        public static string Describe(SceneKind kind)
        {
            switch (kind)
            {
                case SceneKind.Level:
                    return "level";
                case SceneKind.Space:
                    return "space";
                default:
                    return "flat";
            }
        }

        public static string DescribeList(SceneKind[] kinds)
        {
            return string.Join(" or ", Array.ConvertAll(kinds, Describe));
        }

        private static SceneKind[] FindKinds(Command command)
        {
            switch (command)
            {
                case Command.Camera _:
                case Command.Layer _:
                case Command.Scroll _:
                    return FlatKinds;
                case Command.Fade _:
                case Command.LevelCamera _:
                case Command.Wall _:
                case Command.Plane _:
                case Command.Billboard _:
                case Command.Background _:
                case Command.Light _:
                case Command.LevelPlaceBatch _:
                    return WorldKinds;
                case Command.Mesh _:
                case Command.SpacePlaceBatch _:
                    return SpaceKinds;
                default:
                    return null;
            }
        }

        private bool ApplyCommand(Command command)
        {
            switch (command)
            {
                case Command.Dock change:
                    bool hasDockChange = dock != change.Side;
                    dock = change.Side;
                    return hasDockChange && frame != null;
                case Command.Palette set:
                    SetPalette(set.First, set.Colors);
                    return false;
                case Command.Image image:
                    if (image.HasPivot)
                    {
                        CheckPoint(image.Pivot);
                    }
                    UploadImage(
                        image.ImageField,
                        image.Width,
                        image.Height,
                        image.HasPivot ? image.Pivot : null,
                        image.Pixels,
                        false,
                        Array.Empty<byte>(),
                        Array.Empty<BlendPixel>()
                    );
                    return false;
                case Command.ShadedImage shadedImage:
                    if (shadedImage.HasPivot)
                    {
                        CheckPoint(shadedImage.Pivot);
                    }
                    UploadImage(
                        shadedImage.Image,
                        shadedImage.Width,
                        shadedImage.Height,
                        shadedImage.HasPivot ? shadedImage.Pivot : null,
                        shadedImage.Pixels,
                        shadedImage.IsWide,
                        shadedImage.Shades,
                        shadedImage.Blends
                    );
                    return false;
                case Command.Pivot pivot:
                    var point = new Point(pivot.X, pivot.Y);
                    CheckPoint(point);
                    FindImage(pivot.Image).Pivot = point;
                    return false;
                case Command.Frame replacement:
                    SceneImage target = FindImage(replacement.Image);
                    ushort[] replacementPixels = ReadPixels(
                        replacement.Pixels,
                        (long)target.Width * target.Height
                    );
                    PrepareImage(replacement.Image, SceneImage.NeedsWide(replacementPixels), false)
                        .Replace(replacementPixels);
                    return false;
                case Command.Patch patch:
                    ushort[] pixels = ReadPixels(
                        patch.Pixels,
                        (long)patch.Area.Width * patch.Area.Height
                    );
                    PrepareImage(patch.Image, SceneImage.NeedsWide(pixels), false)
                        .Patch(patch.Area, pixels);
                    return false;
                case Command.Fill fill:
                    PrepareImage(fill.Image, SceneImage.IsWideIndex(fill.Color), false)
                        .Fill(fill.Area, fill.Color);
                    return false;
                case Command.Blit blit:
                    Draw(
                        blit.Image,
                        blit.Source,
                        blit.Shade < byte.MaxValue,
                        (image, source) =>
                            image.Blit(source, blit.Area, blit.SourceArea, blit.Shade, palette)
                    );
                    return false;
                case Command.ColumnBatch batch:
                    Draw(
                        batch.Image,
                        batch.Source,
                        HasShade(batch.Columns),
                        (image, source) => image.DrawColumns(source, batch.Columns, palette)
                    );
                    return false;
                case Command.SpanBatch batch:
                    Draw(
                        batch.Image,
                        batch.Source,
                        HasShade(batch.Spans),
                        (image, source) => image.DrawSpans(source, batch.Spans, palette)
                    );
                    return false;
                case Command.LineBatch batch:
                    bool isWide = false;
                    foreach (Line line in batch.Lines)
                    {
                        isWide |= SceneImage.IsWideIndex(line.Color);
                    }
                    PrepareImage(batch.Image, isWide, false).DrawLines(batch.Lines);
                    return false;
                case Command.DestroyImage destroy:
                    DestroyImage(destroy.Image);
                    return false;
                default:
                    return ApplyScene(command);
            }
        }

        public void Clear()
        {
            palette = PaletteShadeTable.Empty;
            dock = DockSide.Top;
            images.Clear();
            scene = null;
            frame = null;
            hasChange = false;
        }

        public long GetMemory()
        {
            long memory = 0;
            foreach (SceneImage image in images.Values)
            {
                memory += image.GetMemory();
            }
            if (scene != null)
            {
                memory += GetSceneMemory(scene.Area) + scene.ObjectMemory;
            }
            return memory;
        }

        public DockSide GetDock()
        {
            return dock;
        }

        public RegionLayout GetRegionLayout()
        {
            return new RegionLayout(frame, dock);
        }

        public SceneImage FindImageOrNull(uint id)
        {
            return images.TryGetValue(id, out SceneImage image) ? image : null;
        }

        public Rgba[] ResolveImage(uint id)
        {
            return FindImage(id).CreateColors(palette);
        }

        public (
            SceneKind Kind,
            SceneRectangle Area,
            double Scale,
            Rgba Background,
            SceneCamera Camera
        )? GetScene()
        {
            if (scene == null)
            {
                return null;
            }
            return (scene.Kind, scene.Area, scene.Scale, scene.Background, scene.Camera);
        }

        public LevelSettings? GetLevel()
        {
            return scene?.Level;
        }

        public long GetTriangleCount()
        {
            return scene?.TriangleCount ?? 0;
        }

        public IReadOnlyDictionary<uint, SceneObject> GetObjects()
        {
            return scene?.Objects ?? new SortedDictionary<uint, SceneObject>();
        }

        private bool ApplyScene(Command command)
        {
            switch (command)
            {
                case Command.Scene create:
                    CreateScene(create.Kind, create.Area, create.Scale, create.Background);
                    return false;
                case Command.SceneArea place:
                    PlaceScene(place.Area, place.Scale);
                    return false;
                case Command.Camera camera:
                    CheckPosition(camera.X);
                    CheckPosition(camera.Y);
                    CheckScale(camera.Zoom);
                    FindScene().Camera = new SceneCamera(camera.X, camera.Y, camera.Zoom);
                    return false;
                case Command.Show _:
                    return Show();
                case Command.DestroyScene _:
                    FindScene();
                    bool hasPreviousFrame = frame != null;
                    scene = null;
                    frame = null;
                    return hasPreviousFrame;
                case Command.Sprite _:
                case Command.Rectangle _:
                case Command.Circle _:
                case Command.Polygon _:
                case Command.Segment _:
                case Command.Text _:
                case Command.Tilemap _:
                    FindScene();
                    (uint id, SceneObject sceneObject) = CreateObject(command);
                    AddObject(id, sceneObject);
                    return false;
                case Command.Fade fade:
                    SetFade(fade.Distance, fade.Level);
                    return false;
                case Command.Flash flash:
                    SceneState flashState = FindScene();
                    flashState.Level = new LevelSettings(
                        flashState.Level.Camera,
                        flashState.Level.FadeDistance,
                        flashState.Level.FadeLevel,
                        Rgba.FromRgba(flash.Color)
                    );
                    return false;
                case Command.LevelCamera camera:
                    PlaceLevelCamera(camera);
                    return false;
                case Command.Wall _:
                case Command.Plane _:
                case Command.Billboard _:
                case Command.Background _:
                case Command.Mesh _:
                    (uint levelId, SceneObject levelObject) = CreateLevelObject(command);
                    AddObject(levelId, levelObject);
                    return false;
                default:
                    ApplyChange(command);
                    return false;
            }
        }

        private void ApplyChange(Command command)
        {
            switch (command)
            {
                case Command.Place place:
                    CheckPosition(place.X);
                    CheckPosition(place.Y);
                    CheckFlat(place.Object);
                    ChangeObject(
                        place.Object,
                        change =>
                        {
                            change.X = place.X;
                            change.Y = place.Y;
                        }
                    );
                    break;
                case Command.PlaceBatch batch:
                    PlaceObjects(batch.Places);
                    break;
                case Command.LevelPlaceBatch batch:
                    PlaceBillboards(batch.Places);
                    break;
                case Command.SpacePlaceBatch batch:
                    PlaceMeshes(batch.Places);
                    break;
                case Command.Light light:
                    FindLitContent(light.Object);
                    ChangeObject(light.Object, change => change.Light = light.Level);
                    break;
                case Command.Rotate rotate:
                    CheckAngle(rotate.Rotation);
                    CheckFlat(rotate.Object);
                    ChangeObject(rotate.Object, change => change.Rotation = rotate.Rotation);
                    break;
                case Command.Scale scale:
                    CheckScale(scale.ScaleX);
                    CheckScale(scale.ScaleY);
                    CheckFlatOrBillboard(scale.Object);
                    ChangeObject(
                        scale.Object,
                        change =>
                        {
                            change.ScaleX = scale.ScaleX;
                            change.ScaleY = scale.ScaleY;
                        }
                    );
                    break;
                case Command.Order order:
                    CheckFlat(order.Object);
                    ChangeObject(order.Object, change => change.Order = order.OrderField);
                    break;
                case Command.Tint tint:
                    CheckFlatOrBillboard(tint.Object);
                    ChangeObject(tint.Object, change => change.Tint = Rgba.FromRgba(tint.Color));
                    break;
                case Command.Visibility visibility:
                    ChangeObject(
                        visibility.Object,
                        change => change.IsVisible = visibility.IsVisible
                    );
                    break;
                case Command.Layer layer:
                    CheckFlat(layer.Object);
                    ChangeObject(layer.Object, change => change.IsScreen = layer.IsScreen);
                    break;
                case Command.Scroll scroll:
                    CheckScroll(scroll.X);
                    CheckScroll(scroll.Y);
                    CheckFlat(scroll.Object);
                    ChangeObject(
                        scroll.Object,
                        change =>
                        {
                            change.ScrollX = scroll.X;
                            change.ScrollY = scroll.Y;
                        }
                    );
                    break;
                case Command.SetSprite set:
                    SetSprite(set.Object, set.Image, set.Source);
                    break;
                case Command.SetText set:
                    CheckText(set.Text);
                    var text = (TextContent)FindContent(set.Object, "text", typeof(TextContent));
                    ChangeObject(
                        set.Object,
                        change =>
                            change.Content = new TextContent(
                                set.Text,
                                text.Size,
                                text.Color,
                                text.IsSharp
                            )
                    );
                    break;
                case Command.SetTiles set:
                    SetTiles(set.Object, set.Area, set.Tiles);
                    break;
                case Command.DestroyObject destroy:
                    SceneState state = FindScene();
                    if (!state.Objects.TryGetValue(destroy.Object, out SceneObject removal))
                    {
                        throw new TerminalCommandException($"there is no object {destroy.Object}");
                    }
                    state.Objects.Remove(destroy.Object);
                    state.TriangleCount -= removal.Content.GetTriangleCount(
                        state.Level.FadeDistance
                    );
                    state.ObjectMemory -= removal.Content.GetMemory();
                    break;
            }
        }

        /// <summary>A palette never shrinks; the indices it skips become transparent.</summary>
        private void SetPalette(uint first, IReadOnlyList<uint> colors)
        {
            long end = (long)first + colors.Count;
            if (end > PaletteLimit)
            {
                throw new TerminalCommandException(
                    $"a palette has at most {PaletteLimit} colors, not {end}"
                );
            }
            Rgba[] current = palette.Colors;
            var result = new Rgba[Math.Max(current.Length, end)];
            Array.Copy(current, result, current.Length);
            for (int index = 0; index < colors.Count; index++)
            {
                result[first + index] = Rgba.FromRgba(colors[index]);
            }
            palette = new PaletteShadeTable(result);
            foreach (SceneImage image in images.Values)
            {
                image.ClearColors();
            }
        }

        private void UploadImage(
            uint id,
            uint width,
            uint height,
            Point pivot,
            IReadOnlyList<ushort> pixels,
            bool isWide,
            IReadOnlyList<byte> shades,
            IReadOnlyList<BlendPixel> blends
        )
        {
            CheckSize(width, height);
            images.TryGetValue(id, out SceneImage previous);
            if (
                previous != null
                && (previous.Width != width || previous.Height != height)
                && FindUser(id, out uint user)
            )
            {
                throw new TerminalCommandException(
                    $"image {id} is used by object {user}; its replacement must be {previous.Width} × {previous.Height} pixels"
                );
            }
            long count = (long)width * height;
            CheckMemory(
                SceneImage.GetUploadMemory(count, pixels, isWide, shades.Count > 0, blends.Count),
                previous?.GetMemory() ?? 0
            );
            ushort[] indices = ReadPixels(pixels, count);
            SceneImage.CheckAdditions(count, shades, blends);
            images[id] = new SceneImage((int)width, (int)height, indices, isWide, shades, blends)
            {
                Pivot = pivot,
            };
        }

        private static ushort[] ReadPixels(IReadOnlyList<ushort> pixels, long count)
        {
            if (pixels.Count != count)
            {
                throw new TerminalCommandException(
                    $"the command has {pixels.Count} pixels; {count} are needed"
                );
            }
            var indices = new ushort[pixels.Count];
            for (int index = 0; index < pixels.Count; index++)
            {
                indices[index] = pixels[index];
            }
            return indices;
        }

        private void DestroyImage(uint id)
        {
            FindImage(id);
            if (FindUser(id, out uint user))
            {
                throw new TerminalCommandException($"image {id} is used by object {user}");
            }
            images.Remove(id);
        }

        private bool FindUser(uint image, out uint user)
        {
            user = 0;
            if (scene == null)
            {
                return false;
            }
            foreach (KeyValuePair<uint, SceneObject> pair in scene.Objects)
            {
                if (pair.Value.Content.TryGetImage(out uint objectImage) && objectImage == image)
                {
                    user = pair.Key;
                    return true;
                }
            }
            return false;
        }

        private void Draw(
            uint target,
            uint source,
            bool hasShades,
            Action<SceneImage, SceneImage> draw
        )
        {
            SceneImage sourceImage = FindImage(source);
            SceneImage targetImage = PrepareImage(
                target,
                sourceImage.IsWide,
                hasShades || sourceImage.HasShades
            );
            draw(targetImage, target == source ? sourceImage.Copy() : sourceImage);
        }

        private SceneImage PrepareImage(uint id, bool isWide, bool hasShades)
        {
            SceneImage image = FindImage(id);
            CheckMemory(image.GetGrowth(isWide, hasShades), 0);
            image.Prepare(isWide, hasShades);
            return image;
        }

        private static bool HasShade(IReadOnlyList<Column> columns)
        {
            foreach (Column column in columns)
            {
                if (column.Shade < byte.MaxValue)
                {
                    return true;
                }
            }
            return false;
        }

        private static bool HasShade(IReadOnlyList<Span> spans)
        {
            foreach (Span span in spans)
            {
                if (span.Shade < byte.MaxValue)
                {
                    return true;
                }
            }
            return false;
        }

        private void CreateScene(SceneKind kind, SceneRectangle area, double scale, uint background)
        {
            if (scene != null)
            {
                throw new TerminalCommandException("the terminal has a scene");
            }
            CheckSceneArea(area, scale);
            CheckMemory(GetSceneMemory(area), 0);
            scene = new SceneState
            {
                Kind = kind,
                Area = area,
                Scale = scale,
                Background = Rgba.FromRgba(background | 0xff),
                Camera = new SceneCamera(area.Width / 2.0, area.Height / 2.0, 1),
                Level = LevelSettings.Default,
            };
        }

        private void PlaceScene(SceneRectangle area, double scale)
        {
            SceneState state = FindScene();
            CheckSceneArea(area, scale);
            CheckMemory(GetSceneMemory(area), GetSceneMemory(state.Area));
            state.Area = area;
            state.Scale = scale;
        }

        private bool Show()
        {
            SceneState state = FindScene();
            if (!hasChange && frame != null)
            {
                return false;
            }
            var objects = new List<FrameObject>(state.Objects.Count);
            foreach (KeyValuePair<uint, SceneObject> pair in state.Objects)
            {
                if (pair.Value.IsVisible)
                {
                    pair.Value.IsInFrame = true;
                    objects.Add(new FrameObject(pair.Key, pair.Value));
                }
            }
            objects.Sort(
                (first, second) =>
                    first.Object.Order != second.Object.Order
                        ? first.Object.Order.CompareTo(second.Object.Order)
                        : first.Id.CompareTo(second.Id)
            );
            var frameImages = new Dictionary<uint, FrameImage>();
            foreach (FrameObject entry in objects)
            {
                if (
                    entry.Object.Content.TryGetImage(out uint id)
                    && !frameImages.ContainsKey(id)
                    && images.TryGetValue(id, out SceneImage image)
                )
                {
                    frameImages[id] = image.CreateFrame(palette);
                }
            }
            showCount++;
            hasChange = false;
            frame = new SceneFrame(
                showCount,
                state.Kind,
                state.Area,
                (float)state.Scale,
                state.Background,
                state.Camera,
                state.Level,
                objects,
                frameImages
            );
            return true;
        }

        private (uint Id, SceneObject Object) CreateObject(Command command)
        {
            uint id;
            ObjectContent content;
            Placement placement;
            int order;
            switch (command)
            {
                case Command.Sprite sprite:
                    CheckSource(sprite.Image, sprite.Source);
                    CheckPoint(sprite.Pivot);
                    (id, content, placement, order) = (
                        sprite.Object,
                        new SpriteContent(
                            sprite.Image,
                            sprite.Source,
                            sprite.Pivot,
                            sprite.HasPivot
                        ),
                        sprite.Placement,
                        sprite.Order
                    );
                    break;
                case Command.Text text:
                    CheckText(text.TextField);
                    if (text.Size < TextSizeMinimum || text.Size > TextSizeLimit)
                    {
                        throw new TerminalCommandException(
                            $"text size {text.Size} is outside 4 to 128 pixels"
                        );
                    }
                    (id, content, placement, order) = (
                        text.Object,
                        new TextContent(
                            text.TextField,
                            text.Size,
                            Rgba.FromRgba(text.Color),
                            text.IsSharp
                        ),
                        text.Placement,
                        text.Order
                    );
                    break;
                case Command.Tilemap map:
                    FindImage(map.Image);
                    if (
                        map.TileWidth == 0
                        || map.TileWidth > SizeLimit
                        || map.TileHeight == 0
                        || map.TileHeight > SizeLimit
                        || map.Columns == 0
                        || map.Columns > TileLimit
                        || map.Rows == 0
                        || map.Rows > TileLimit
                    )
                    {
                        throw new TerminalCommandException(
                            "a tile map has 1 to 256 columns and rows and tiles of 1 to 1024 pixels per side"
                        );
                    }
                    CheckTileCount(map.Tiles, (long)map.Columns * map.Rows);
                    (id, content, placement, order) = (
                        map.Object,
                        new TilemapContent(
                            map.Image,
                            map.TileWidth,
                            map.TileHeight,
                            map.Columns,
                            map.Rows,
                            CopyTiles(map.Tiles)
                        ),
                        map.Placement,
                        map.Order
                    );
                    break;
                default:
                    (id, content, placement, order) = CreateShape(command);
                    break;
            }
            CheckPlacement(placement);
            return (id, new SceneObject(content, placement, order));
        }

        private static (uint, ObjectContent, Placement, int) CreateShape(Command command)
        {
            switch (command)
            {
                case Command.Rectangle rectangle:
                    CheckPosition(rectangle.Area.X);
                    CheckPosition(rectangle.Area.Y);
                    CheckExtent(rectangle.Area.Width);
                    CheckExtent(rectangle.Area.Height);
                    return (
                        rectangle.Object,
                        CreateFill(
                            ShapeGeometry.CreateRectangle(rectangle.Area),
                            rectangle.Fill,
                            rectangle.Outline,
                            rectangle.OutlineWidth
                        ),
                        rectangle.Placement,
                        rectangle.Order
                    );
                case Command.Circle circle:
                    CheckPoint(circle.Center);
                    CheckExtent(circle.Radius);
                    return (
                        circle.Object,
                        CreateFill(
                            ShapeGeometry.CreateCircle(circle.Center, circle.Radius),
                            circle.Fill,
                            circle.Outline,
                            circle.OutlineWidth
                        ),
                        circle.Placement,
                        circle.Order
                    );
                case Command.Polygon polygon:
                    return (
                        polygon.Object,
                        CreateFill(
                            CheckPolygon(polygon.Points),
                            polygon.Fill,
                            polygon.Outline,
                            polygon.OutlineWidth
                        ),
                        polygon.Placement,
                        polygon.Order
                    );
                default:
                    var segment = (Command.Segment)command;
                    var start = new Point(segment.X0, segment.Y0);
                    var end = new Point(segment.X1, segment.Y1);
                    CheckPoint(start);
                    CheckPoint(end);
                    CheckExtent(segment.Width);
                    return (
                        segment.Object,
                        new SegmentContent(start, end, Rgba.FromRgba(segment.Color), segment.Width),
                        segment.Placement,
                        segment.Order
                    );
            }
        }

        private static ShapeContent CreateFill(
            Point[] points,
            uint fill,
            uint outline,
            double outlineWidth
        )
        {
            CheckExtent(outlineWidth);
            return new ShapeContent(
                points,
                Rgba.FromRgba(fill),
                Rgba.FromRgba(outline),
                outlineWidth
            );
        }

        private void AddObject(uint id, SceneObject sceneObject)
        {
            long memory = GetMemory();
            SceneState state = FindScene();
            state.Objects.TryGetValue(id, out SceneObject previous);
            double fade = state.Level.FadeDistance;
            long previousTriangles = previous?.Content.GetTriangleCount(fade) ?? 0;
            long previousMemory = previous?.Content.GetMemory() ?? 0;
            if (previous == null && state.Objects.Count >= ObjectLimit)
            {
                throw new TerminalCommandException("a terminal has at most 4096 objects");
            }
            long triangleCount = Add(
                state.TriangleCount - previousTriangles,
                sceneObject.Content.GetTriangleCount(fade)
            );
            if (triangleCount > TriangleLimit)
            {
                throw new TerminalCommandException("the scene would use more than 20000 triangles");
            }
            if (memory - previousMemory + sceneObject.Content.GetMemory() > MemoryLimit)
            {
                throw new TerminalCommandException(
                    $"images and the scene would use more than {MemoryLimit} bytes"
                );
            }
            state.TriangleCount = triangleCount;
            state.ObjectMemory =
                state.ObjectMemory - previousMemory + sceneObject.Content.GetMemory();
            state.Objects[id] = sceneObject;
        }

        /// <summary>Copy captured objects before mutation.</summary>
        private void ChangeObject(uint id, Action<SceneObject> change)
        {
            SceneState state = FindScene();
            if (!state.Objects.TryGetValue(id, out SceneObject current))
            {
                throw new TerminalCommandException($"there is no object {id}");
            }
            if (current.IsInFrame)
            {
                current = current.Copy();
                state.Objects[id] = current;
            }
            change(current);
        }

        private void SetTiles(uint id, Area area, IReadOnlyList<ushort> tiles)
        {
            var map = (TilemapContent)FindContent(id, "tile map", typeof(TilemapContent));
            if (
                area.X < 0
                || area.Y < 0
                || (long)area.X + area.Width > map.Columns
                || (long)area.Y + area.Height > map.Rows
            )
            {
                throw new TerminalCommandException(
                    $"tile area {area.X}, {area.Y}, {area.Width} × {area.Height} isn't inside the {map.Columns} × {map.Rows} tiles of object {id}"
                );
            }
            CheckTileCount(tiles, (long)area.Width * area.Height);
            ChangeObject(
                id,
                change =>
                    change.Content = ((TilemapContent)change.Content).ReplaceTiles(area, tiles)
            );
        }

        private ObjectContent FindContent(uint id, string kind, Type type)
        {
            SceneState state = FindScene();
            if (!state.Objects.TryGetValue(id, out SceneObject sceneObject))
            {
                throw new TerminalCommandException($"there is no object {id}");
            }
            if (sceneObject.Content.GetType() != type)
            {
                throw new TerminalCommandException($"object {id} isn't a {kind}");
            }
            return sceneObject.Content;
        }

        private SceneState FindScene()
        {
            if (scene == null)
            {
                throw new TerminalCommandException("there is no scene");
            }
            return scene;
        }

        private SceneImage FindImage(uint id)
        {
            if (!images.TryGetValue(id, out SceneImage image))
            {
                throw new TerminalCommandException($"there is no image {id}");
            }
            return image;
        }

        private void CheckSource(uint image, Area source)
        {
            SceneImage sourceImage = FindImage(image);
            if (
                source.X < 0
                || source.Y < 0
                || source.Width == 0
                || source.Height == 0
                || (long)source.X + source.Width > sourceImage.Width
                || (long)source.Y + source.Height > sourceImage.Height
            )
            {
                throw new TerminalCommandException(
                    $"source area {source.X}, {source.Y}, {source.Width} × {source.Height} isn't inside image {image} of {sourceImage.Width} × {sourceImage.Height} pixels"
                );
            }
        }

        private static void CheckTileCount(IReadOnlyList<ushort> tiles, long count)
        {
            if (tiles.Count != count)
            {
                throw new TerminalCommandException(
                    $"the command has {tiles.Count} tiles; {count} are needed"
                );
            }
        }

        private static void CheckText(string text)
        {
            if (text.Length > TextLimit)
            {
                throw new TerminalCommandException(
                    $"a text has at most 256 UTF-16 units, not {text.Length}"
                );
            }
        }

        private static void CheckPlacement(Placement placement)
        {
            CheckPosition(placement.X);
            CheckPosition(placement.Y);
            CheckAngle(placement.Rotation);
            CheckScale(placement.ScaleX);
            CheckScale(placement.ScaleY);
        }

        private static Point[] CheckPolygon(IReadOnlyList<Point> points)
        {
            if (points.Count < 3 || points.Count > PointLimit)
            {
                throw new TerminalCommandException(
                    $"a polygon has 3 to 64 points, not {points.Count}"
                );
            }
            foreach (Point point in points)
            {
                CheckPoint(point);
            }
            ShapeGeometry.CheckConvexity(points);
            var result = new Point[points.Count];
            for (int index = 0; index < result.Length; index++)
            {
                result[index] = points[index];
            }
            return result;
        }

        private static void CheckPoint(Point point)
        {
            CheckPosition(point.X);
            CheckPosition(point.Y);
        }

        private static void CheckPosition(double value)
        {
            if (!(value >= -PositionLimit && value <= PositionLimit))
            {
                throw new TerminalCommandException(
                    $"{FormatNumber(value)} is outside -65536 to 65536 pixels or world units"
                );
            }
        }

        private static void CheckExtent(double value)
        {
            if (!(value >= 0 && value <= PositionLimit))
            {
                throw new TerminalCommandException(
                    $"{FormatNumber(value)} is outside 0 to 65536 pixels or world units"
                );
            }
        }

        private static void CheckAngle(double value)
        {
            if (double.IsNaN(value) || double.IsInfinity(value))
            {
                throw new TerminalCommandException(
                    $"angle {FormatNumber(value)} isn't a finite number of degrees"
                );
            }
        }

        private static void CheckScale(double value)
        {
            double magnitude = Math.Abs(value);
            if (!(magnitude >= ScaleMinimum && magnitude <= ObjectScaleLimit))
            {
                throw new TerminalCommandException(
                    $"scale {FormatNumber(value)} is outside 0.00390625 to 64 (a negative scale mirrors)"
                );
            }
        }

        private static void CheckScroll(double value)
        {
            if (!(value >= -ScrollLimit && value <= ScrollLimit))
            {
                throw new TerminalCommandException(
                    $"scroll factor {FormatNumber(value)} is outside -64 to 64"
                );
            }
        }

        private static void CheckShift(double shift, uint height)
        {
            if (!(shift >= -(double)height && shift <= height))
            {
                throw new TerminalCommandException(
                    $"shift {FormatNumber(shift)} is outside -{height} to {height} scene pixels"
                );
            }
        }

        private static void CheckSceneArea(SceneRectangle area, double scale)
        {
            CheckPosition(area.X);
            CheckPosition(area.Y);
            CheckSize(area.Width, area.Height);
            if (!(scale >= ScaleMinimum && scale <= ScaleLimit))
            {
                throw new TerminalCommandException(
                    $"scale {FormatNumber(scale)} is outside 0.00390625 to 16 UI pixels per scene pixel"
                );
            }
        }

        /// <summary>Match Rust f64 Display formatting in failure messages.</summary>
        private static string FormatNumber(double value)
        {
            if (double.IsNaN(value))
            {
                return "NaN";
            }
            if (double.IsInfinity(value))
            {
                return value > 0 ? "inf" : "-inf";
            }
            return Typeport.Typecast.Termbase.FloatText.Write(value);
        }

        private static void CheckSize(uint width, uint height)
        {
            if (width == 0 || height == 0 || width > SizeLimit || height > SizeLimit)
            {
                throw new TerminalCommandException(
                    $"{width} × {height} pixels is outside 1 to 1024 per side"
                );
            }
        }

        private void CheckMemory(long addition, long replacement)
        {
            if (GetMemory() - replacement + addition > MemoryLimit)
            {
                throw new TerminalCommandException(
                    $"images and the scene would use more than {MemoryLimit} bytes"
                );
            }
        }

        private static long GetSceneMemory(SceneRectangle area)
        {
            return (long)area.Width * area.Height * ScenePixelMemory;
        }

        private static long Add(long first, long second)
        {
            return first > long.MaxValue - second ? long.MaxValue : first + second;
        }

        private void SetSprite(uint id, uint image, Area source)
        {
            CheckSource(image, source);
            SceneState state = FindScene();
            if (!state.Objects.TryGetValue(id, out SceneObject current))
            {
                throw new TerminalCommandException($"there is no object {id}");
            }
            switch (current.Content)
            {
                case SpriteContent sprite:
                    ChangeObject(
                        id,
                        change =>
                            change.Content = new SpriteContent(
                                image,
                                source,
                                sprite.Pivot,
                                sprite.HasPivot
                            )
                    );
                    break;
                case BillboardContent billboard:
                    ChangeObject(
                        id,
                        change =>
                            change.Content = new BillboardContent(
                                image,
                                source,
                                billboard.Pivot,
                                billboard.HasPivot,
                                billboard.Z
                            )
                    );
                    break;
                default:
                    string kind = state.Kind == SceneKind.Flat ? "sprite" : "sprite or billboard";
                    throw new TerminalCommandException($"object {id} isn't a {kind}");
            }
        }

        /// <summary>Atomic across all placements.</summary>
        private void PlaceObjects(IReadOnlyList<FlatPlace> places)
        {
            foreach (FlatPlace place in places)
            {
                CheckPosition(place.X);
                CheckPosition(place.Y);
                CheckAngle(place.Rotation);
                CheckFlat(place.Object);
            }
            foreach (FlatPlace place in places)
            {
                ChangeObject(
                    place.Object,
                    change =>
                    {
                        change.X = place.X;
                        change.Y = place.Y;
                        change.Rotation = place.Rotation;
                    }
                );
            }
        }

        /// <summary>Atomic across all placements.</summary>
        private void PlaceBillboards(IReadOnlyList<LevelPlace> places)
        {
            foreach (LevelPlace place in places)
            {
                CheckPosition(place.X);
                CheckPosition(place.Y);
                CheckPosition(place.Z);
                FindContent(place.Object, "billboard", typeof(BillboardContent));
            }
            foreach (LevelPlace place in places)
            {
                ChangeObject(
                    place.Object,
                    change =>
                    {
                        var billboard = (BillboardContent)change.Content;
                        change.X = place.X;
                        change.Y = place.Y;
                        change.Content = new BillboardContent(
                            billboard.Image,
                            billboard.Source,
                            billboard.Pivot,
                            billboard.HasPivot,
                            place.Z
                        );
                    }
                );
            }
        }

        private void CheckFlat(uint id)
        {
            if (!FindObject(id).Content.IsFlat)
            {
                throw new TerminalCommandException($"object {id} isn't a 2D object");
            }
        }

        private void CheckFlatOrBillboard(uint id)
        {
            ObjectContent content = FindObject(id).Content;
            if (!content.IsFlat && !(content is BillboardContent))
            {
                throw new TerminalCommandException($"object {id} isn't a 2D object or billboard");
            }
        }

        private SceneObject FindObject(uint id)
        {
            if (!FindScene().Objects.TryGetValue(id, out SceneObject sceneObject))
            {
                throw new TerminalCommandException($"there is no object {id}");
            }
            return sceneObject;
        }

        private void FindLitContent(uint id)
        {
            SceneState state = FindScene();
            if (!state.Objects.TryGetValue(id, out SceneObject sceneObject))
            {
                throw new TerminalCommandException($"there is no object {id}");
            }
            if (
                !(
                    sceneObject.Content is WallContent
                    || sceneObject.Content is PlaneContent
                    || sceneObject.Content is MeshContent
                    || sceneObject.Content is BillboardContent
                )
            )
            {
                throw new TerminalCommandException(
                    $"object {id} isn't a wall, plane, mesh or billboard"
                );
            }
        }

        private void SetFade(double distance, byte level)
        {
            CheckExtent(distance);
            SceneState state = FindScene();
            long triangleCount = 0;
            foreach (SceneObject sceneObject in state.Objects.Values)
            {
                triangleCount = Add(triangleCount, sceneObject.Content.GetTriangleCount(distance));
            }
            if (triangleCount > TriangleLimit)
            {
                throw new TerminalCommandException("the scene would use more than 20000 triangles");
            }
            state.TriangleCount = triangleCount;
            state.Level = new LevelSettings(state.Level.Camera, distance, level, state.Level.Flash);
        }

        private void PlaceLevelCamera(Command.LevelCamera camera)
        {
            CheckPosition(camera.X);
            CheckPosition(camera.Y);
            CheckPosition(camera.Z);
            CheckAngle(camera.Angle);
            if (!(camera.Pitch >= -PitchLimit && camera.Pitch <= PitchLimit))
            {
                throw new TerminalCommandException(
                    $"pitch {FormatNumber(camera.Pitch)} is outside -85 to 85 degrees"
                );
            }
            if (
                !(
                    camera.FieldOfView >= FieldOfViewMinimum
                    && camera.FieldOfView <= FieldOfViewLimit
                )
            )
            {
                throw new TerminalCommandException(
                    $"field of view {FormatNumber(camera.FieldOfView)} is outside 30 to 120 degrees"
                );
            }
            SceneState state = FindScene();
            CheckShift(camera.Shift, state.Area.Height);
            state.Level = new LevelSettings(
                new LevelCamera(
                    camera.X,
                    camera.Y,
                    camera.Z,
                    camera.Angle,
                    camera.Pitch,
                    camera.FieldOfView,
                    camera.Shift
                ),
                state.Level.FadeDistance,
                state.Level.FadeLevel,
                state.Level.Flash
            );
        }

        private (uint Id, SceneObject Object) CreateLevelObject(Command command)
        {
            switch (command)
            {
                case Command.Wall wall:
                    FindImage(wall.Image);
                    foreach (
                        double value in new[]
                        {
                            wall.X0,
                            wall.Y0,
                            wall.X1,
                            wall.Y1,
                            wall.Bottom,
                            wall.Top,
                            wall.U,
                            wall.V,
                        }
                    )
                    {
                        CheckPosition(value);
                    }
                    if (wall.Bottom > wall.Top)
                    {
                        throw new TerminalCommandException(
                            $"a wall's bottom {FormatNumber(wall.Bottom)} is above its top {FormatNumber(wall.Top)}"
                        );
                    }
                    return (
                        wall.Object,
                        CreateLit(
                            new WallContent(
                                wall.Image,
                                new Point(wall.X0, wall.Y0),
                                new Point(wall.X1, wall.Y1),
                                wall.Bottom,
                                wall.Top,
                                wall.U,
                                wall.V
                            ),
                            Identity,
                            wall.Light
                        )
                    );
                case Command.Plane plane:
                    FindImage(plane.Image);
                    Point[] points = CheckPolygon(plane.Points);
                    CheckPosition(plane.Z);
                    CheckPosition(plane.U);
                    CheckPosition(plane.V);
                    return (
                        plane.Object,
                        CreateLit(
                            new PlaneContent(plane.Image, points, plane.Z, plane.U, plane.V),
                            Identity,
                            plane.Light
                        )
                    );
                case Command.Mesh mesh:
                    return CreateMesh(mesh);
                case Command.Billboard billboard:
                    CheckSource(billboard.Image, billboard.Source);
                    CheckPoint(billboard.Pivot);
                    CheckPosition(billboard.Z);
                    var placement = new Placement(
                        billboard.X,
                        billboard.Y,
                        0,
                        billboard.ScaleX,
                        billboard.ScaleY
                    );
                    CheckPlacement(placement);
                    return (
                        billboard.Object,
                        CreateLit(
                            new BillboardContent(
                                billboard.Image,
                                billboard.Source,
                                billboard.Pivot,
                                billboard.HasPivot,
                                billboard.Z
                            ),
                            placement,
                            billboard.Light
                        )
                    );
                default:
                    var background = (Command.Background)command;
                    FindImage(background.Image);
                    CheckPosition(background.Top);
                    if (background.TurnWidth == 0 || background.TurnWidth > TurnWidthLimit)
                    {
                        throw new TerminalCommandException(
                            $"turn width {background.TurnWidth} is outside 1 to 16777216 texels"
                        );
                    }
                    return (
                        background.Object,
                        CreateLit(
                            new BackgroundContent(
                                background.Image,
                                background.TurnWidth,
                                background.Top
                            ),
                            Identity,
                            byte.MaxValue
                        )
                    );
            }
        }

        /// <summary>Atomic across all placements.</summary>
        private void PlaceMeshes(IReadOnlyList<SpacePlace> places)
        {
            foreach (SpacePlace place in places)
            {
                CheckPosition(place.X);
                CheckPosition(place.Y);
                CheckPosition(place.Z);
                CheckAngle(place.Yaw);
                CheckAngle(place.Pitch);
                CheckAngle(place.Roll);
                FindContent(place.Object, "mesh", typeof(MeshContent));
            }
            foreach (SpacePlace place in places)
            {
                ChangeObject(
                    place.Object,
                    change =>
                    {
                        var mesh = (MeshContent)change.Content;
                        change.X = place.X;
                        change.Y = place.Y;
                        change.Rotation = place.Yaw;
                        change.Content = mesh.Turn(place.Z, place.Pitch, place.Roll);
                    }
                );
            }
        }

        private (uint Id, SceneObject Object) CreateMesh(Command.Mesh mesh)
        {
            FindImage(mesh.Image);
            if (mesh.Vertices.Count < 3 || mesh.Vertices.Count > VertexLimit)
            {
                throw new TerminalCommandException(
                    $"a mesh has 3 to 65536 vertices, not {mesh.Vertices.Count}"
                );
            }
            if (mesh.Triangles.Count == 0)
            {
                throw new TerminalCommandException("a mesh has at least one triangle");
            }
            var vertices = new MeshVertex[mesh.Vertices.Count];
            for (int index = 0; index < vertices.Length; index++)
            {
                MeshVertex vertex = mesh.Vertices[index];
                CheckPosition(vertex.X);
                CheckPosition(vertex.Y);
                CheckPosition(vertex.Z);
                CheckPosition(vertex.U);
                CheckPosition(vertex.V);
                vertices[index] = vertex;
            }
            var triangles = new MeshTriangle[mesh.Triangles.Count];
            for (int index = 0; index < triangles.Length; index++)
            {
                MeshTriangle triangle = mesh.Triangles[index];
                foreach (uint vertex in new[] { triangle.A, triangle.B, triangle.C })
                {
                    if (vertex >= vertices.Length)
                    {
                        throw new TerminalCommandException(
                            $"triangle {index} of the mesh names vertex {vertex} of {vertices.Length}"
                        );
                    }
                }
                triangles[index] = triangle;
            }
            var placement = new Placement(mesh.X, mesh.Y, mesh.Yaw, mesh.Scale, mesh.Scale);
            CheckPlacement(placement);
            CheckPosition(mesh.Z);
            CheckAngle(mesh.Pitch);
            CheckAngle(mesh.Roll);
            return (
                mesh.Object,
                CreateLit(
                    new MeshContent(mesh.Image, vertices, triangles, mesh.Z, mesh.Pitch, mesh.Roll),
                    placement,
                    mesh.Light
                )
            );
        }

        private static SceneObject CreateLit(ObjectContent content, Placement placement, byte light)
        {
            return new SceneObject(content, placement, 0) { Light = light };
        }

        private static ushort[] CopyTiles(IReadOnlyList<ushort> tiles)
        {
            var result = new ushort[tiles.Count];
            for (int index = 0; index < result.Length; index++)
            {
                result[index] = tiles[index];
            }
            return result;
        }

        private sealed class SceneState
        {
            public SceneKind Kind;
            public SceneRectangle Area;
            public double Scale;
            public Rgba Background;
            public SceneCamera Camera;
            public LevelSettings Level;
            public readonly SortedDictionary<uint, SceneObject> Objects =
                new SortedDictionary<uint, SceneObject>();
            public long TriangleCount;

            public long ObjectMemory;
        }
    }
}
