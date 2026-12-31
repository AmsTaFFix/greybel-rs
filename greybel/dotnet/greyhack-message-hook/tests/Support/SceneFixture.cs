using GreyHackMessageHook.TerminalExtension;
using Newtonsoft.Json.Linq;

namespace GreyHackMessageHook.Tests.Support;

/// <summary>SceneModel state in the shared scene.json format.</summary>
internal static class SceneFixture
{
    public static readonly string[] Keys =
    {
        "images",
        "memory",
        "triangles",
        "scene",
        "objects",
        "frame",
        "frame_images",
    };

    public static IEnumerable<JObject> ReadAll()
    {
        string path = Path.Combine(AppContext.BaseDirectory, "Fixtures", "scene.json");
        return JArray.Parse(File.ReadAllText(path)).Cast<JObject>();
    }

    public static SceneModel Apply(params Command[] commands)
    {
        var model = new SceneModel();
        foreach (Command command in commands)
        {
            model.Apply(command);
        }
        return model;
    }

    public static JToken Describe(SceneModel model, string key, JToken expectation)
    {
        switch (key)
        {
            case "images":
                var images = new JObject();
                foreach (JProperty property in ((JObject)expectation).Properties())
                {
                    images[property.Name] = DescribeImage(model, uint.Parse(property.Name));
                }
                return images;
            case "memory":
                return model.GetMemory();
            case "triangles":
                return model.GetTriangleCount();
            case "scene":
                return DescribeScene(model);
            case "objects":
                return new JArray(
                    model.GetObjects().Select(pair => DescribeObject(pair.Key, pair.Value))
                );
            case "frame_images":
                return DescribeFrameImages(model.GetRegionLayout().Scene);
            default:
                return DescribeFrame(model.GetRegionLayout().Scene);
        }
    }

    public static string DescribeColor(Rgba color) =>
        $"{color.R:x2}{color.G:x2}{color.B:x2}{color.A:x2}";

    private static JToken DescribeImage(SceneModel model, uint id)
    {
        SceneImage? image = model.FindImageOrNull(id);
        if (image == null)
        {
            return JValue.CreateNull();
        }
        var value = new JObject
        {
            ["width"] = image.Width,
            ["height"] = image.Height,
            ["pixels"] = new JArray(model.ResolveImage(id).Select(DescribeColor)),
        };
        if (image.Pivot != null)
        {
            value["pivot"] = DescribePoint(image.Pivot);
        }
        return value;
    }

    private static JToken DescribeScene(SceneModel model)
    {
        var scene = model.GetScene();
        if (scene == null)
        {
            return JValue.CreateNull();
        }
        var (kind, area, scale, background, camera) = scene.Value;
        var value = new JObject
        {
            ["kind"] = kind.ToString(),
            ["area"] = DescribeRectangle(area),
            ["scale"] = scale,
            ["background"] = DescribeColor(background),
            ["camera"] = DescribeCamera(camera),
        };
        if (kind != SceneKind.Flat)
        {
            value["level"] = DescribeLevel(model.GetLevel()!.Value);
        }
        return value;
    }

    /// <summary><c>[x, y, z, angle, pitch, field of view, shift]</c>, <c>[fade distance, fade level]</c> and the flash color.</summary>
    private static JObject DescribeLevel(LevelSettings level)
    {
        LevelCamera camera = level.Camera;
        return new JObject
        {
            ["camera"] = new JArray(
                camera.X,
                camera.Y,
                camera.Z,
                camera.Angle,
                camera.Pitch,
                camera.FieldOfView,
                camera.Shift
            ),
            ["fade"] = new JArray(level.FadeDistance, (int)level.FadeLevel),
            ["flash"] = DescribeColor(level.Flash),
        };
    }

    private static JToken DescribeFrame(SceneFrame? frame)
    {
        if (frame == null)
        {
            return JValue.CreateNull();
        }
        var value = new JObject
        {
            ["version"] = frame.Version,
            ["area"] = DescribeRectangle(frame.Area),
            ["scale"] = (double)frame.Scale,
            ["background"] = DescribeColor(frame.Background),
            ["camera"] = DescribeCamera(frame.Camera),
            ["objects"] = new JArray(frame.Objects.Select(entry => entry.Id)),
            ["images"] = new JArray(frame.Images.Keys.OrderBy(id => id)),
        };
        if (frame.Kind != SceneKind.Flat)
        {
            value["level"] = DescribeLevel(frame.Level);
        }
        else if (frame.Level.Flash.A > 0)
        {
            value["flash"] = DescribeColor(frame.Level.Flash);
        }
        return value;
    }

    private static JToken DescribeFrameImages(SceneFrame? frame)
    {
        if (frame == null)
        {
            return JValue.CreateNull();
        }
        var images = new JObject();
        foreach (KeyValuePair<uint, FrameImage> pair in frame.Images.OrderBy(pair => pair.Key))
        {
            images[pair.Key.ToString()] = new JArray(pair.Value.GetColors().Select(DescribeColor));
        }
        return images;
    }

    private static JObject DescribeObject(uint id, SceneObject sceneObject)
    {
        var value = new JObject
        {
            ["id"] = id,
            ["kind"] = sceneObject.Content.Kind,
            ["placement"] = new JArray(
                sceneObject.X,
                sceneObject.Y,
                sceneObject.Rotation,
                sceneObject.ScaleX,
                sceneObject.ScaleY
            ),
            ["order"] = sceneObject.Order,
            ["tint"] = DescribeColor(sceneObject.Tint),
            ["isVisible"] = sceneObject.IsVisible,
        };
        if (sceneObject.IsScreen)
        {
            value["isScreen"] = true;
        }
        if (sceneObject.ScrollX != 1 || sceneObject.ScrollY != 1)
        {
            value["scroll"] = new JArray(sceneObject.ScrollX, sceneObject.ScrollY);
        }
        switch (sceneObject.Content)
        {
            case SpriteContent sprite:
                value["image"] = sprite.Image;
                value["source"] = DescribeArea(sprite.Source);
                value["pivot"] = DescribePoint(sprite.Pivot);
                value["hasPivot"] = sprite.HasPivot;
                break;
            case ShapeContent shape:
                value["points"] = new JArray(shape.Points.Select(DescribePoint));
                value["fill"] = DescribeColor(shape.Fill);
                value["outline"] = DescribeColor(shape.Outline);
                value["outlineWidth"] = shape.OutlineWidth;
                break;
            case SegmentContent segment:
                value["start"] = DescribePoint(segment.Start);
                value["end"] = DescribePoint(segment.End);
                value["color"] = DescribeColor(segment.Color);
                value["width"] = segment.Width;
                break;
            case TextContent text:
                value["text"] = text.Text;
                value["size"] = text.Size;
                value["color"] = DescribeColor(text.Color);
                if (text.IsSharp)
                {
                    value["isSharp"] = true;
                }
                break;
            case TilemapContent map:
                value["image"] = map.Image;
                value["tileWidth"] = map.TileWidth;
                value["tileHeight"] = map.TileHeight;
                value["columns"] = map.Columns;
                value["rows"] = map.Rows;
                value["tiles"] = new JArray(map.Tiles.Select(tile => (int)tile));
                break;
            case WallContent wall:
                value["image"] = wall.Image;
                value["start"] = DescribePoint(wall.Start);
                value["end"] = DescribePoint(wall.End);
                value["bottom"] = wall.Bottom;
                value["top"] = wall.Top;
                value["texel"] = new JArray(wall.U, wall.V);
                value["light"] = (int)sceneObject.Light;
                break;
            case PlaneContent plane:
                value["image"] = plane.Image;
                value["points"] = new JArray(plane.Points.Select(DescribePoint));
                value["z"] = plane.Z;
                value["texel"] = new JArray(plane.U, plane.V);
                value["light"] = (int)sceneObject.Light;
                break;
            case BillboardContent billboard:
                value["image"] = billboard.Image;
                value["source"] = DescribeArea(billboard.Source);
                value["pivot"] = DescribePoint(billboard.Pivot);
                value["hasPivot"] = billboard.HasPivot;
                value["z"] = billboard.Z;
                value["light"] = (int)sceneObject.Light;
                break;
            case MeshContent mesh:
                value["image"] = mesh.Image;
                value["vertices"] = new JArray(
                    mesh.Vertices.Select(vertex => new JArray(
                        vertex.X,
                        vertex.Y,
                        vertex.Z,
                        vertex.U,
                        vertex.V
                    ))
                );
                value["triangles"] = new JArray(
                    mesh.Triangles.Select(triangle => new JArray(
                        triangle.A,
                        triangle.B,
                        triangle.C
                    ))
                );
                value["z"] = mesh.Z;
                value["pitch"] = mesh.Pitch;
                value["roll"] = mesh.Roll;
                value["light"] = (int)sceneObject.Light;
                break;
            case BackgroundContent background:
                value["image"] = background.Image;
                value["turnWidth"] = background.TurnWidth;
                value["top"] = background.Top;
                break;
        }
        return value;
    }

    private static JArray DescribeArea(Area area) => new(area.X, area.Y, area.Width, area.Height);

    private static JArray DescribeRectangle(SceneRectangle area) =>
        new(area.X, area.Y, area.Width, area.Height);

    private static JArray DescribePoint(Point point) => new(point.X, point.Y);

    private static JArray DescribeCamera(SceneCamera camera) =>
        new(camera.X, camera.Y, camera.Zoom);
}
