using GreyHackMessageHook.TerminalExtension;
using GreyHackMessageHook.Tests.Support;
using Newtonsoft.Json.Linq;

namespace GreyHackMessageHook.Tests;

public class CommandBatchTest
{
    [Fact]
    public void ShouldDecodeSharedBatches()
    {
        foreach (JObject fixture in ReadFixture()["batches"]!.Cast<JObject>())
        {
            string line = fixture.Value<string>("line")!;
            List<CommandBatch.Result> results = CommandBatch.ReadCommands(line)!;
            JArray fixtureCommands = (JArray)fixture["commands"]!;

            Assert.True(CommandBatch.IsLine(line));
            Assert.Equal(fixtureCommands.Count, results.Count);
            for (int index = 0; index < results.Count; index++)
            {
                Assert.Null(results[index].Error);
                Assert.True(
                    CommandJson.AreEqual(
                        fixtureCommands[index],
                        CommandJson.Write(results[index].Command!)
                    ),
                    $"{fixture.Value<string>("name")}: command {index}"
                );
            }
            uint sequence = fixture.Value<uint?>("sequence") ?? 0;
            Assert.True(CommandBatch.TryReadSequence(line, out uint lineSequence));
            Assert.Equal(sequence, lineSequence);
            if (fixture["compression"] == null)
            {
                Assert.Equal(
                    line,
                    CommandBatch.WriteCommands(
                        results.Select(result => result.Command!).ToArray(),
                        sequence
                    )
                );
            }
        }
    }

    [Fact]
    public void ShouldReadValidLines()
    {
        foreach (JObject fixture in ReadFixture()["valid_lines"]!.Cast<JObject>())
        {
            string line = CommandLine.Create(fixture);
            List<CommandBatch.Result> results = CommandBatch.ReadCommands(line)!;
            JArray fixtureCommands = (JArray)fixture["commands"]!;

            Assert.True(CommandBatch.TryReadSequence(line, out uint sequence));
            Assert.Equal(fixture.Value<uint>("sequence"), sequence);
            Assert.Equal(fixtureCommands.Count, results.Count);
            for (int index = 0; index < results.Count; index++)
            {
                Assert.Null(results[index].Error);
                Assert.True(
                    CommandJson.AreEqual(
                        fixtureCommands[index],
                        CommandJson.Write(results[index].Command!)
                    ),
                    $"{fixture.Value<string>("name")}: command {index}"
                );
            }
        }
    }

    [Fact]
    public void ShouldCountTheSharedMissingLines()
    {
        foreach (JObject fixture in ReadFixture()["sequences"]!.Cast<JObject>())
        {
            var sequence = new LineSequence();
            var counts = new List<uint>();
            foreach (JToken step in fixture["events"]!)
            {
                switch (step.Type == JTokenType.String ? step.Value<string>() : null)
                {
                    case "hello":
                        sequence.Start();
                        break;
                    case "end":
                        sequence.End();
                        break;
                    case null:
                        counts.Add(sequence.Read(step.Value<uint>()));
                        break;
                    default:
                        throw new InvalidOperationException($"unknown event {step}");
                }
            }

            Assert.Equal(fixture["missing"]!.Values<uint>(), counts);
        }
    }

    [Fact]
    public void ShouldReadNoSequenceNumberFromOtherHeaders()
    {
        foreach (
            string line in new[]
            {
                CommandBatch.WriteResponse(new Response.Error("a")),
                CommandBatch.Prefix + "0,0,1|27|" + CommandBatch.Suffix,
                CommandBatch.Prefix + "0,1,0,1,2,3||" + CommandBatch.Suffix,
                "text",
            }
        )
        {
            Assert.False(CommandBatch.TryReadSequence(line, out _), line);
        }
    }

    [Fact]
    public void ShouldWriteSharedResponses()
    {
        foreach (JObject fixture in ReadFixture()["responses"]!.Cast<JObject>())
        {
            Response response = CommandJson.ReadResponse(fixture["response"]!);

            Assert.Equal(fixture.Value<string>("line"), CommandBatch.WriteResponse(response));
            Assert.True(
                JToken.DeepEquals(
                    fixture["response"],
                    CommandJson.WriteResponse(
                        CommandBatch.ReadResponse(fixture.Value<string>("line")!)!
                    )
                )
            );
        }
    }

    [Fact]
    public void ShouldReadInvalidLinesUpToTheirFailures()
    {
        foreach (JObject fixture in ReadFixture()["invalid_lines"]!.Cast<JObject>())
        {
            List<CommandBatch.Result> results = CommandBatch.ReadCommands(
                CommandLine.Create(fixture)
            )!;
            int count = fixture.Value<int>("commands");

            Assert.Equal(count + 1, results.Count);
            Assert.Equal(count, results.Count(result => result.Command != null));
            Assert.Null(results[^1].Command);
            Assert.NotNull(results[^1].Error);
            Assert.Equal(
                fixture.Value<string>("error"),
                CommandBatch.DescribeFailure(count, null, results[^1].Error!)
            );
        }
    }

    [Fact]
    public void ShouldReadThePixelsAndThePivotOfPackedImages()
    {
        byte[] image = PackedImage.Create(1, 3, 0x05, 0x80, 0x02, 0xff, 0xff, 0x03);

        CommandBatch.Result result = Assert.Single(PackedImage.Read(1, image));

        var command = Assert.IsType<Command.Image>(result.Command);
        Assert.Equal(300u, command.ImageField);
        Assert.Equal(3u, command.Width);
        Assert.Equal(1u, command.Height);
        Assert.True(command.HasPivot);
        Assert.Equal(1.5, command.Pivot.X);
        Assert.Equal(-2, command.Pivot.Y);
        Assert.Equal(new ushort[] { 5, 256, 65535 }, command.Pixels);
    }

    [Fact]
    public void ShouldFailAtTheEndOfEveryTruncatedPackedImage()
    {
        byte[] image = PackedImage.Create(1, 3, 0x05, 0x80, 0x02, 0xff, 0xff, 0x03);

        for (int length = 0; length < image.Length; length++)
        {
            PackedImage.AssertError("unexpected end of input", 0, image[..length]);
        }
    }

    [Fact]
    public void ShouldRefuseInvalidPackedImages()
    {
        byte[] image = PackedImage.Create(1, 1, 0x05);
        byte[] largePixel = PackedImage.Create(1, 1, 0x80, 0x80, 0x04);
        byte[] largeNumber = PackedImage.Create(1, 1, 0xff, 0xff, 0xff, 0xff, 0x10);
        byte[] longNumber = PackedImage.Create(1, 1, 0x80, 0x80, 0x80, 0x80, 0x80, 0x00);
        byte[] missingPixels = PackedImage.Create(1, 0xff, 0xff, 0xff, 0xff, 0x0f, 0x05);

        PackedImage.AssertError("trailing input", 1, image.Append((byte)0).ToArray());
        PackedImage.AssertError("a pixel is too large", 0, largePixel);
        PackedImage.AssertError("a number is too large", 0, largeNumber);
        PackedImage.AssertError("a number is too large", 0, longNumber);
        PackedImage.AssertError("unexpected end of input", 0, missingPixels);
    }

    [Fact]
    public void ShouldConvertTheSharedKeyTextsBothWays()
    {
        foreach (JObject fixture in ReadFixture()["keys"]!.Cast<JObject>())
        {
            string text = fixture.Value<string>("text")!;
            ushort code = fixture.Value<ushort>("code");

            Assert.Equal(code, TerminalKey.Parse(text));
            Assert.Equal(text, TerminalKey.ToText(code));
        }
        foreach (string text in ReadFixture()["unknown_keys"]!.Values<string>()!)
        {
            Assert.Null(TerminalKey.Parse(text));
        }
        Assert.Null(TerminalKey.ToText(29));
        Assert.Null(TerminalKey.ToText(0x85));
    }

    [Fact]
    public void ShouldGiveEveryCommandTheVariantIndexItsLineCarries()
    {
        JObject batch = ReadFixture()["batches"]!.Cast<JObject>().First();
        foreach (
            CommandBatch.Result result in CommandBatch.ReadCommands(batch.Value<string>("line")!)!
        )
        {
            string line = CommandBatch.WriteCommands(new[] { result.Command! });
            string index = line.Split('|', ',')[4];

            Assert.Equal(index, CommandBatch.GetIndex(result.Command!).ToString());
            Assert.Equal(
                CommandBatch.GetName(result.Command!),
                CommandBatch.FindName(uint.Parse(index))
            );
        }
    }

    [Fact]
    public void ShouldRetainLinesWithoutTheFramingAsText()
    {
        foreach (string line in ReadFixture()["not_lines"]!.Values<string>()!)
        {
            Assert.False(CommandBatch.IsLine(line));
            Assert.Null(CommandBatch.ReadCommands(line));
            Assert.Null(CommandBatch.ReadResponse(line));
        }
    }

    [Fact]
    public void ShouldSplitUpdatesAtEveryCommandAndShowFailures()
    {
        string show = CommandBatch.WriteCommands(new Command[] { new Command.Show() });
        string unknown = CommandBatch.Prefix + "0,0,0,1|99|" + CommandBatch.Suffix;

        TerminalOutput output = TerminalOutput.Split(
            "a\nb\n" + show + "\n" + unknown + "\nc",
            true
        );

        Assert.True(output.HasCommandLines);
        Assert.Equal(show.Length + unknown.Length, output.CommandCharacterCount);
        Assert.Equal(1, output.ShowCount);
        Assert.Equal(4, output.Segments.Count);
        Assert.Equal("a\nb", output.Segments[0].Text);
        Assert.IsType<Command.Show>(output.Segments[1].Command);
        Assert.Equal(0, output.Segments[1].Index);
        Assert.Contains(
            "terminal extension: command 0: the line isn't valid termbase text: no variant 99",
            output.Segments[2].Text
        );
        Assert.Equal("c", output.Segments[3].Text);
        Assert.False(TerminalOutput.Split("plain", false).HasCommandLines);
    }

    [Fact]
    public void ShouldReadAPrintedLineWithLineBreaksInItsStringsAsOneCommandLine()
    {
        const string text = "FIRST\nSECOND\r\u0007\u001b~";
        string line = CommandBatch.WriteCommands(
            new Command[] { new Command.SetText(3, text), new Command.Show() }
        );

        TerminalOutput output = TerminalOutput.Split("a\n" + line + "\nb", true);

        Assert.Equal(4, output.Segments.Count);
        Assert.Equal(text, Assert.IsType<Command.SetText>(output.Segments[1].Command).Text);
        Assert.IsType<Command.Show>(output.Segments[2].Command);
        Assert.Equal("b", output.Segments[3].Text);
        Assert.Equal(line.Length, output.CommandCharacterCount);
    }

    [Fact]
    public void ShouldJoinTheLinesOfAOneLineField()
    {
        Assert.Equal(
            "Ring Runner level 2 of 3",
            TerminalOutput.ToSingleLine("Ring Runner\nlevel 2\r\nof\r3")
        );
    }

    [Fact]
    public void ShouldStartABatchForEveryCommandLine()
    {
        string offset = CommandBatch.WriteCommands(
            new Command[] { new Command.ImageOffset(10) },
            4
        );
        string empty = CommandBatch.WriteCommands(Array.Empty<Command>(), 5);
        string show = CommandBatch.WriteCommands(new Command[] { new Command.Show() }, 6);

        TerminalOutput output = TerminalOutput.Split(
            "a\n" + offset + "\n" + empty + "\n" + show + "\n" + empty,
            false
        );

        Assert.Equal(3, output.Segments.Count);
        Assert.Equal(new[] { 1, 2, 2, 3 }, output.BatchStarts);
        Assert.Equal(new uint[] { 4, 5, 6, 5 }, output.BatchSequences);
    }

    [Fact]
    public void ShouldRetainEmptyLinesAroundCommandLines()
    {
        string show = CommandBatch.WriteCommands(new Command[] { new Command.Show() });
        TerminalOutput output = TerminalOutput.Split("\n" + show + "\n", false);

        Assert.Equal(3, output.Segments.Count);
        Assert.Equal(0, output.CommandCharacterCount);
        Assert.Equal(0, output.ShowCount);
        Assert.Equal("", output.Segments[0].Text);
        Assert.Equal("", output.Segments[2].Text);
    }

    [Fact]
    public void ShouldDescribeMinorAndCommandFailures()
    {
        string future = CommandBatch.Prefix + "1,0,0,0||" + CommandBatch.Suffix;
        List<CommandBatch.Result> results = CommandBatch.ReadCommands(future)!;

        Assert.Equal(
            "terminal extension: command 0: the line is written with terminal-extension 1.1; this terminal reads up to 1.0",
            CommandBatch.DescribeFailure(0, null, results[0].Error!)
        );
        Assert.Equal(
            "terminal extension: command 12 (blit): there is no image 3",
            CommandBatch.DescribeFailure(
                12,
                new Command.Blit(3, 1, new Area(0, 0, 1, 1), new Area(0, 0, 1, 1), 255),
                new TerminalCommandException("there is no image 3")
            )
        );
    }

    private static JObject ReadFixture()
    {
        string path = Path.Combine(AppContext.BaseDirectory, "Fixtures", "commands.json");
        return JObject.Parse(File.ReadAllText(path));
    }
}
