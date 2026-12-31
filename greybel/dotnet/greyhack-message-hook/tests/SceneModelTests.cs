using System.Diagnostics;
using GreyHackMessageHook.TerminalExtension;
using GreyHackMessageHook.Tests.Support;
using Newtonsoft.Json.Linq;
using static GreyHackMessageHook.Tests.Support.SceneCommandFactory;

namespace GreyHackMessageHook.Tests;

public class SceneModelTests
{
    [Fact]
    public void ShouldApplyTheSharedSceneFixtures()
    {
        foreach (JObject fixture in SceneFixture.ReadAll())
        {
            var model = new SceneModel();
            var errors = new List<(int Index, string Message)>();
            JArray commands = (JArray)fixture["commands"]!;
            for (int index = 0; index < commands.Count; index++)
            {
                try
                {
                    model.Apply(CommandJson.Read(commands[index]));
                }
                catch (TerminalCommandException exception)
                {
                    errors.Add((index, exception.Message));
                }
            }

            string name = fixture.Value<string>("name")!;
            var fixtureErrors =
                fixture["errors"]
                    ?.Cast<JObject>()
                    .Select(error => (error.Value<int>("index"), error.Value<string>("message")!))
                    .ToList()
                ?? new List<(int, string)>();
            Assert.True(
                fixtureErrors.SequenceEqual(errors),
                $"{name}: {string.Join("; ", errors)}"
            );
            foreach (string key in SceneFixture.Keys.Where(key => fixture[key] != null))
            {
                JToken actual = SceneFixture.Describe(model, key, fixture[key]!);
                Assert.True(JToken.DeepEquals(fixture[key], actual), $"{name} {key}: {actual}");
            }
        }
    }

    [Fact]
    public void ShouldMatchNaiveLineAndColumnReferenceFixtures()
    {
        foreach (
            JObject fixture in SceneFixture
                .ReadAll()
                .Where(fixture => fixture.Value<bool?>("naive_reference") == true)
        )
        {
            var model = new SceneModel();
            var reference = new SceneModel();
            var sourceHeights = new Dictionary<uint, uint>();
            foreach (JToken json in fixture["commands"]!)
            {
                Command command = CommandJson.Read(json);
                model.Apply(command);
                if (command is Command.Image image)
                {
                    sourceHeights[image.ImageField] = image.Height;
                }
                if (command is Command.ColumnBatch columns)
                {
                    foreach (Column column in columns.Columns)
                    {
                        foreach (
                            (int y, int sourceY) in StepReferenceColumn(
                                column,
                                sourceHeights[columns.Source]
                            )
                        )
                        {
                            reference.Apply(
                                new Command.Blit(
                                    columns.Image,
                                    columns.Source,
                                    new Area(column.X, y, 1, 1),
                                    new Area((int)column.SourceX, sourceY, 1, 1),
                                    column.Shade
                                )
                            );
                        }
                    }
                }
                else if (command is Command.LineBatch batch)
                {
                    foreach (Line line in batch.Lines)
                    {
                        foreach ((int x, int y) in TraceReferenceLine(line))
                        {
                            reference.Apply(
                                new Command.Fill(batch.Image, new Area(x, y, 1, 1), line.Color)
                            );
                        }
                    }
                }
                else
                {
                    reference.Apply(command);
                }
            }
            foreach (uint id in sourceHeights.Keys)
            {
                Assert.Equal(reference.ResolveImage(id), model.ResolveImage(id));
            }
        }
    }

    [Fact]
    public void ShouldComputeTheSharedRegionFixtures()
    {
        string path = Path.Combine(AppContext.BaseDirectory, "Fixtures", "region.json");
        foreach (JObject fixture in JArray.Parse(File.ReadAllText(path)).Cast<JObject>())
        {
            var model = new SceneModel();
            foreach (JToken command in fixture["commands"]!)
            {
                model.Apply(CommandJson.Read(command));
            }
            RegionLayout regionLayout = model.GetRegionLayout();
            float height = fixture["window"]!.Value<float>("height");
            float regionHeight = regionLayout.GetRegionHeightPixels(height);
            bool isTop = regionLayout.Dock == DockSide.Top;

            Assert.Equal(fixture.Value<string>("dock"), regionLayout.Dock.ToString());
            Assert.Equal(fixture["region"]!.Value<float>("height"), regionHeight);
            Assert.Equal(fixture["region"]!.Value<float>("y"), isTop ? 0f : height - regionHeight);
            Assert.Equal(
                fixture["text_area"]!.Value<float>("y"),
                isTop ? regionLayout.GetTextInsetPixels(height) : 0f
            );
            Assert.Equal(
                fixture["text_area"]!.Value<float>("height"),
                regionLayout.GetTextHeightPixels(height)
            );
        }
    }

    [Fact]
    public void ShouldClipHugeLinesBeforePixelWork()
    {
        SceneModel model = SceneFixture.Apply(
            new Command.Palette(0, new uint[] { 0xffffffff, 0xff0000ff }),
            new Command.Image(1, 8, 1, false, NoPivot, new ushort[8])
        );
        var watch = Stopwatch.StartNew();

        model.Apply(new Command.LineBatch(1, new[] { new Line(-2000000000, 0, 2000000000, 0, 1) }));

        Assert.True(watch.Elapsed < TimeSpan.FromSeconds(1), $"huge line took {watch.Elapsed}");
    }

    [Fact]
    public void ShouldReportARegionChangeAtShowDestroyAndADockChangeOfAShownScene()
    {
        var model = new SceneModel();

        Assert.False(
            model.Apply(new Command.Scene(SceneKind.Flat, new SceneRectangle(0, 0, 4, 4), 1, 0))
        );
        Assert.False(model.Apply(new Command.Dock(DockSide.Bottom)));
        Assert.True(model.Apply(new Command.Show()));
        Assert.True(model.Apply(new Command.Dock(DockSide.Top)));
        Assert.False(model.Apply(new Command.Dock(DockSide.Top)));
        Assert.True(model.Apply(new Command.DestroyScene()));
        Assert.True(model.GetRegionLayout().IsEmpty());
    }

    [Fact]
    public void ShouldRetainTheShownFrameWhenObjectsChangeAfterwards()
    {
        SceneModel model = SceneFixture.Apply(
            new Command.Palette(0, new uint[] { 0xff0000ff, 0x00ff00ff }),
            new Command.Image(1, 1, 1, false, NoPivot, new ushort[] { 0 }),
            new Command.Scene(SceneKind.Flat, new SceneRectangle(0, 0, 4, 4), 1, 255),
            new Command.Sprite(1, 1, new Area(0, 0, 1, 1), true, NoPivot, Identity, 0),
            new Command.Show()
        );
        SceneFrame frame = model.GetRegionLayout().Scene!;
        SceneObject firstObject = frame.Objects[0].Object;

        model.Apply(new Command.Place(1, 512, 512));
        model.Apply(new Command.Frame(1, new ushort[] { 1 }));
        model.Apply(new Command.Show());
        SceneFrame next = model.GetRegionLayout().Scene!;

        Assert.Equal(0, frame.Objects[0].Object.X);
        Assert.Equal(Rgba.FromRgba(0xff0000ff), frame.Images[1].GetColors()[0]);
        Assert.NotSame(firstObject, next.Objects[0].Object);
        Assert.Same(firstObject.Content, next.Objects[0].Object.Content);
        Assert.Equal(512, next.Objects[0].Object.X);
        Assert.True(next.Images[1].Version > frame.Images[1].Version);
    }

    [Fact]
    public void ShouldRetainTheLayerScrollAndSharpnessOfAnObjectChangedAfterAShow()
    {
        SceneModel model = SceneFixture.Apply(
            new Command.Scene(SceneKind.Flat, new SceneRectangle(0, 0, 8, 8), 1, 255),
            new Command.Text(1, "a", 8, 0xffffffff, true, Identity, 0),
            new Command.Layer(1, true),
            new Command.Scroll(1, 0.5, 0),
            new Command.Show()
        );
        SceneObject first = model.GetRegionLayout().Scene!.Objects[0].Object;

        model.Apply(new Command.SetText(1, "b"));
        model.Apply(new Command.Show());
        SceneObject next = model.GetRegionLayout().Scene!.Objects[0].Object;

        Assert.NotSame(first, next);
        Assert.Equal("a", ((TextContent)first.Content).Text);
        Assert.True(next.IsScreen);
        Assert.Equal((0.5, 0.0), (next.ScrollX, next.ScrollY));
        Assert.Equal("b", ((TextContent)next.Content).Text);
        Assert.True(((TextContent)next.Content).IsSharp);
    }

    [Fact]
    public void ShouldStoreNoColorsOfAnImageThatDoesNotChangeAfterAShow()
    {
        SceneModel model = ShowOnePixel();
        FrameImage previous = model.GetRegionLayout().Scene!.Images[1];

        model.Apply(new Command.Place(1, 1, 1));
        model.Apply(new Command.Show());
        FrameImage next = model.GetRegionLayout().Scene!.Images[1];

        Assert.False(previous.IsDynamic);
        Assert.NotSame(previous.GetColors(), previous.GetColors());
        Assert.Equal(Rgba.FromRgba(0xff0000ff), previous.GetColors()[0]);
        Assert.Equal(previous.Version, next.Version);
        Assert.Equal(previous.GetColors(), next.GetColors());
    }

    [Fact]
    public void ShouldResolveTheShownColorsBeforeADrawingAfterAPaletteChange()
    {
        SceneModel model = ShowOnePixel();
        FrameImage previous = model.GetRegionLayout().Scene!.Images[1];

        model.Apply(new Command.Palette(0, new uint[] { 0x0000ffff, 0x00ff00ff }));
        model.Apply(new Command.Fill(1, new Area(0, 0, 1, 1), 1));
        model.Apply(new Command.Show());
        FrameImage next = model.GetRegionLayout().Scene!.Images[1];

        Assert.Equal(Rgba.FromRgba(0xff0000ff), previous.GetColors()[0]);
        Assert.Same(previous.GetColors(), previous.GetColors());
        Assert.Equal(Rgba.FromRgba(0x00ff00ff), next.GetColors()[0]);
        Assert.True(next.Version > previous.Version);
    }

    [Fact]
    public void ShouldStoreTheColorsOfAnImageThatChangesAfterAShowUntilItIsQuiet()
    {
        SceneModel model = ShowOnePixel();
        for (ushort color = 0; color < 4; color++)
        {
            model.Apply(new Command.Fill(1, new Area(0, 0, 1, 1), (ushort)(color % 2)));
            model.Apply(new Command.Show());
            FrameImage image = model.GetRegionLayout().Scene!.Images[1];

            Assert.True(image.IsDynamic);
            Assert.Same(image.GetColors(), image.GetColors());
        }
        for (int show = 0; show < 60; show++)
        {
            model.Apply(new Command.Place(1, show + 1, 0));
            model.Apply(new Command.Show());
        }
        FrameImage stable = model.GetRegionLayout().Scene!.Images[1];

        Assert.False(stable.IsDynamic);
        Assert.NotSame(stable.GetColors(), stable.GetColors());
        Assert.Equal(Rgba.FromRgba(0x00ff00ff), stable.GetColors()[0]);
    }

    [Fact]
    public void ShouldOmitAHiddenSpriteFromTheFrameWhileAnotherSpriteUsesItsImage()
    {
        SceneModel model = SceneFixture.Apply(
            new Command.Palette(0, new uint[] { 0x000000ff, 0xd03030ff }),
            new Command.Image(1, 1, 1, false, NoPivot, new ushort[] { 1 }),
            new Command.Scene(SceneKind.Flat, new SceneRectangle(0, 0, 160, 60), 4, 255),
            new Command.Sprite(1, 1, new Area(0, 0, 1, 1), true, NoPivot, Identity, 0),
            new Command.Sprite(2, 1, new Area(0, 0, 1, 1), true, NoPivot, Identity, 0),
            new Command.Show()
        );

        model.Apply(new Command.Visibility(1, false));
        Assert.True(model.Apply(new Command.Show()));
        SceneFrame frame = model.GetRegionLayout().Scene!;

        Assert.Equal(new uint[] { 2 }, frame.Objects.Select(entry => entry.Id));
        Assert.Equal(new uint[] { 1 }, frame.Images.Keys);
    }

    [Fact]
    public void ShouldReportOnlyAShowThatMadeANewFrame()
    {
        SceneModel model = SceneFixture.Apply(
            new Command.Palette(0, new uint[] { 0xff0000ff }),
            new Command.Image(1, 1, 1, false, NoPivot, new ushort[] { 0 }),
            new Command.Scene(SceneKind.Level, new SceneRectangle(0, 0, 4, 4), 1, 255)
        );

        Assert.True(model.Apply(new Command.Show()));
        SceneFrame frame = model.GetRegionLayout().Scene!;
        Assert.False(model.Apply(new Command.Show()));
        Assert.False(model.Apply(new Command.Dock(DockSide.Top)));
        Assert.False(model.Apply(new Command.Show()));
        Assert.Same(frame, model.GetRegionLayout().Scene);
        model.Apply(new Command.LevelCamera(1, 0, 0, 0, 0, 90, 0));
        Assert.True(model.Apply(new Command.Show()));
        Assert.NotSame(frame, model.GetRegionLayout().Scene);
    }

    [Fact]
    public void ShouldRefuseObjectsPastTheObjectLimit()
    {
        SceneModel model = CreateScene();
        for (uint id = 0; id < SceneModel.ObjectLimit; id++)
        {
            model.Apply(CreateSegment(id));
        }

        TerminalCommandException exception = Assert.Throws<TerminalCommandException>(() =>
            model.Apply(CreateText(SceneModel.ObjectLimit))
        );
        model.Apply(CreateText(0));

        Assert.Equal("a terminal has at most 4096 objects", exception.Message);
    }

    [Fact]
    public void ShouldRefuseShapesPastTheTriangleLimit()
    {
        SceneModel model = CreateScene();
        for (uint id = 0; id < 2000; id++)
        {
            model.Apply(
                new Command.Rectangle(
                    id,
                    new ShapeArea(0, 0, 1, 1),
                    0xff0000ff,
                    0xffffffff,
                    0.25,
                    Identity,
                    0
                )
            );
        }

        TerminalCommandException exception = Assert.Throws<TerminalCommandException>(() =>
            model.Apply(CreateSegment(2000))
        );
        model.Apply(CreateSegment(0));
        model.Apply(CreateSegment(2000));

        Assert.Equal("the scene would use more than 20000 triangles", exception.Message);
    }

    [Fact]
    public void ShouldRefuseImagesScenesAndTilesPastTheMemoryLimit()
    {
        // 13,421,771 pixels of 5 bytes and 3 of 6, one byte below the limit.
        var commands = new List<Command> { CreateWidePalette() };
        for (uint id = 0; id < 12; id++)
        {
            commands.Add(CreateImage(id, 1024, 1024, 0));
        }
        commands.Add(CreateImage(12, 1024, 819, 0));
        commands.Add(CreateImage(13, 201, 1, 0));
        commands.Add(CreateImage(14, 3, 1, 256));
        SceneModel model = SceneFixture.Apply(commands.ToArray());

        TerminalCommandException image = Assert.Throws<TerminalCommandException>(() =>
            model.Apply(CreateImage(15, 1, 1, 0))
        );
        TerminalCommandException scene = Assert.Throws<TerminalCommandException>(() =>
            model.Apply(new Command.Scene(SceneKind.Flat, new SceneRectangle(0, 0, 1, 1), 1, 0))
        );

        Assert.Equal(SceneModel.MemoryLimit - 1, model.GetMemory());
        Assert.Equal("images and the scene would use more than 67108864 bytes", image.Message);
        Assert.Equal(image.Message, scene.Message);
    }

    [Fact]
    public void ShouldCountOneBytePerIndexBelow256AndNoShadesUntilAShadedDrawing()
    {
        SceneModel model = SceneFixture.Apply(
            CreateWidePalette(),
            CreateImage(1, 10, 10, 255),
            CreateImage(2, 10, 10, 0),
            CreateBlit(2, 1, byte.MaxValue)
        );

        Assert.Equal(2 * 100 * 5, model.GetMemory());
    }

    [Fact]
    public void ShouldWidenTheIndicesAtTheFirstIndexOf256OrMore()
    {
        SceneModel model = SceneFixture.Apply(
            CreateWidePalette(),
            CreateImage(1, 10, 10, 0),
            new Command.Fill(1, new Area(0, 0, 1, 1), 255)
        );
        Assert.Equal(100 * 5, model.GetMemory());

        model.Apply(new Command.Fill(1, new Area(9, 9, 1, 1), 256));
        Assert.Equal(100 * 6, model.GetMemory());

        model.Apply(CreateImage(2, 10, 10, 0));
        model.Apply(CreateBlit(2, 1, byte.MaxValue));
        Assert.Equal(2 * 100 * 6, model.GetMemory());

        model.Apply(CreateImage(1, 10, 10, 0));
        Assert.Equal(100 * 5 + 100 * 6, model.GetMemory());
    }

    [Fact]
    public void ShouldCountAShadePerPixelFromTheFirstShadedDrawing()
    {
        SceneModel model = SceneFixture.Apply(
            CreateWidePalette(),
            CreateImage(1, 10, 10, 1),
            CreateImage(2, 10, 10, 1),
            CreateImage(3, 10, 10, 1),
            CreateBlit(2, 1, 128)
        );
        Assert.Equal(3 * 100 * 5 + 100, model.GetMemory());

        model.Apply(CreateBlit(3, 2, byte.MaxValue));
        Assert.Equal(3 * 100 * 5 + 2 * 100, model.GetMemory());
    }

    [Fact]
    public void ShouldRefuseAWideningOrShadingPastTheMemoryLimit()
    {
        // 13,422,060 pixels of 5 bytes and 698,372 of 6, two bytes below the limit.
        var commands = new List<Command> { CreateWidePalette() };
        for (uint id = 0; id < 12; id++)
        {
            commands.Add(CreateImage(id, 1024, 1024, 0));
        }
        commands.Add(CreateImage(12, 1024, 682, 256));
        commands.Add(CreateImage(13, 2, 1, 0));
        commands.Add(CreateImage(14, 812, 1, 0));
        commands.Add(CreateImage(15, 4, 1, 256));
        SceneModel model = SceneFixture.Apply(commands.ToArray());
        Assert.Equal(SceneModel.MemoryLimit - 2, model.GetMemory());

        model.Apply(CreateBlit(13, 0, 128));
        Assert.Equal(SceneModel.MemoryLimit, model.GetMemory());

        Assert.Throws<TerminalCommandException>(() =>
            model.Apply(CreateBlit(13, 12, byte.MaxValue))
        );
        Assert.Throws<TerminalCommandException>(() => model.Apply(CreateBlit(0, 0, 128)));
        Assert.Equal(SceneModel.MemoryLimit, model.GetMemory());
    }

    [Fact]
    public void ShouldNameEveryCommandAsTheRustCrateDoes()
    {
        Assert.Equal(27u, CommandBatch.GetIndex(new Command.Show()));
        Assert.Equal("show", CommandBatch.GetName(new Command.Show()));
        Assert.Equal(45u, CommandBatch.GetIndex(new Command.DestroyObject(1)));
        Assert.Equal("destroy_object", CommandBatch.GetName(new Command.DestroyObject(1)));
    }

    [Fact]
    public void ShouldInsetAShapeOutlineOrCoverItEntirely()
    {
        List<double[]> square = ShapeGeometry.CreatePolygon(
            ShapeGeometry.CreateRectangle(new ShapeArea(0, 0, 1024, 1024))
        );

        List<double[]>? inner = ShapeGeometry.Inset(square, 256);
        List<double[]>? emptyInset = ShapeGeometry.Inset(square, 512);

        Assert.NotNull(inner);
        Assert.Equal(new[] { 256.0, 256.0 }, inner![0]);
        Assert.Equal(new[] { 768.0, 768.0 }, inner[2]);
        Assert.Null(emptyInset);
    }

    [Fact]
    public void ShouldFollowTheImagePivotUnlessTheObjectHasItsOwn()
    {
        var source = new Area(2, 1, 4, 4);
        var own = new Point(0.5, 3);
        var imagePivot = new Point(4, 5.5);
        var sprite = new SpriteContent(1, source, own, false);
        var billboard = new BillboardContent(1, source, own, true, 0);

        Point pivot = sprite.GetPivot(imagePivot);

        Assert.Equal((2.0, 4.5), (pivot.X, pivot.Y));
        Assert.Same(own, sprite.GetPivot(null));
        Assert.Same(own, billboard.GetPivot(imagePivot));
    }
}
