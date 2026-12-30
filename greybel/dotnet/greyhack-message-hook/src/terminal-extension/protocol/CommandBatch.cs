#nullable enable
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.IO.Compression;
using Typeport.Typecast.Binary.Errors;
using Typeport.Typecast.Termbase;
using Typeport.Typecast.Termbase.Read;
using Typeport.Typecast.Termbase.Write;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// One printed terminal extension line: <c>ESC ] gb ;</c>, the header, <c>|</c>, the numbers, <c>|</c>, the
    /// strings, then BEL. The header is the schema minor, the sequence number, the compression and the count of
    /// commands, decimal and separated by commas. With compression 2 the header adds a count of bytes, the numbers are
    /// empty and the strings are the commands in the binary codec, compressed as raw DEFLATE and packed 15 bits per
    /// termbase unit. Compression 1 has the same form, but its commands are images that <see cref="ImageBatchReader"/>
    /// reads; nothing writes it. A response line has no sequence number and carries one response with compression 0.
    /// </summary>
    public static class CommandBatch
    {
        public const ushort Minor = 0;
        public const string Prefix = "\u001b]gb;";
        public const char Suffix = '\u0007';
        public const uint Version = 1;

        private const ulong NoCompression = 0;
        private const ulong ImageCompression = 1;
        private const ulong DeflateCompression = 2;
        private const char Separator = '|';
        private const string CommandLayout =
            "the minor, the sequence number, the compression and a count";
        private const string ResponseLayout = "the minor, the compression and a count";

        private const int CommandHeaderCount = 4;
        private const int ResponseHeaderCount = 3;

        /// <summary>
        /// Bytes a compressed batch may inflate to, so a short line can't claim more memory than images and the scene
        /// may use.
        /// </summary>
        private const int InflatedLimit = SceneModel.MemoryLimit;

        /// <summary>Command names by variant index, as failures and logs show them.</summary>
        private static readonly string[] Names =
        {
            "hello",
            "size",
            "text_size",
            "resize",
            "maximize",
            "restore",
            "move",
            "title",
            "dock",
            "remove_lines",
            "replace_line",
            "scroll_lock",
            "begin",
            "commit",
            "palette",
            "image",
            "frame",
            "patch",
            "fill",
            "blit",
            "columns",
            "spans",
            "lines",
            "destroy_image",
            "scene",
            "scene_area",
            "camera",
            "show",
            "destroy_scene",
            "sprite",
            "rectangle",
            "circle",
            "polygon",
            "segment",
            "text",
            "tilemap",
            "place",
            "rotate",
            "scale",
            "order",
            "tint",
            "visibility",
            "set_sprite",
            "set_text",
            "set_tiles",
            "destroy_object",
            "fade",
            "flash",
            "level_camera",
            "wall",
            "plane",
            "billboard",
            "background",
            "light",
            "place_batch",
            "level_place_batch",
            "mesh",
            "space_place_batch",
            "pivot",
            "shaded_image",
            "image_offset",
            "layer",
            "scroll",
            "set_snapshot_sections",
        };

        public readonly struct Result
        {
            public readonly Command? Command;
            public readonly TerminalCommandException? Error;

            public Result(Command command)
            {
                Command = command;
                Error = null;
            }

            public Result(TerminalCommandException error)
            {
                Command = null;
                Error = error;
            }
        }

        public static bool IsLine(string line)
        {
            return FindBody(line, 0, line.Length, out _, out _);
        }

        /// <summary>
        /// The request line of a <c>user_input</c> prompt, from <see cref="Prefix"/> to the first <see cref="Suffix"/>
        /// after it; null for a prompt without one.
        /// </summary>
        public static string? FindPromptLine(string prompt)
        {
            int start = prompt.IndexOf(Prefix, StringComparison.Ordinal);
            if (start < 0)
            {
                return null;
            }
            int end = prompt.IndexOf(Suffix, start);
            return end < 0 ? null : prompt.Substring(start, end + 1 - start);
        }

        /// <param name="sequence">1 for a program's first printed line; 0 disables sequence checks.</param>
        public static string WriteCommands(IReadOnlyList<Command> commands, uint sequence = 0)
        {
            var writer = new TermbaseWriter { Minor = Minor };
            foreach (Command command in commands)
            {
                CommandCodec.Write(writer, command);
            }
            return Prefix
                + Minor.ToString(CultureInfo.InvariantCulture)
                + ","
                + sequence.ToString(CultureInfo.InvariantCulture)
                + ","
                + NoCompression.ToString(CultureInfo.InvariantCulture)
                + ","
                + commands.Count.ToString(CultureInfo.InvariantCulture)
                + Separator
                + writer.Values
                + Separator
                + writer.Buffer
                + Suffix;
        }

        /// <summary>Null for terminal text. An encoding failure ends the batch after an error result.</summary>
        public static List<Result>? ReadCommands(string line)
        {
            return ReadCommands(line, 0, line.Length);
        }

        public static List<Result>? ReadCommands(string text, int start, int end)
        {
            if (!FindBody(text, start, end, out int bodyStart, out int bodyEnd))
            {
                return null;
            }

            ulong[] header;
            TermbaseReader reader;
            try
            {
                string body = text.Substring(bodyStart, bodyEnd - bodyStart);
                reader = Open(body, CommandLayout, out header);
                if ((header.Length != 3 && header.Length != 4) || header[0] > uint.MaxValue)
                {
                    throw CreateHeaderError(GetHeader(body), CommandLayout);
                }
            }
            catch (TerminalCommandException error)
            {
                return new List<Result> { new Result(error) };
            }

            switch (header[1])
            {
                case NoCompression when header.Length == 3:
                    return ReadTermbaseCommands(header[2], reader);
                case ImageCompression when header.Length == 4:
                case DeflateCompression when header.Length == 4:
                    return ReadCompressedCommands(header[1], header[2], header[3], reader);
                case NoCompression:
                case ImageCompression:
                case DeflateCompression:
                    return new List<Result>
                    {
                        new Result(CreateHeaderLengthError(header[1], CommandHeaderCount)),
                    };
                default:
                    return new List<Result> { new Result(CreateCompressionError(header[1])) };
            }
        }

        public static bool TryReadSequence(string text, int start, int end, out uint sequence)
        {
            sequence = 0;
            if (!FindBody(text, start, end, out int bodyStart, out int bodyEnd))
            {
                return false;
            }
            int headerEnd = text.IndexOf(Separator, bodyStart, bodyEnd - bodyStart);
            if (headerEnd < 0)
            {
                return false;
            }
            string[] parts = text.Substring(bodyStart, headerEnd - bodyStart).Split(',');
            if (parts.Length != 4 && parts.Length != 5)
            {
                return false;
            }
            foreach (string part in parts)
            {
                if (!IsDecimal(part))
                {
                    return false;
                }
            }
            return uint.TryParse(
                parts[1],
                NumberStyles.None,
                CultureInfo.InvariantCulture,
                out sequence
            );
        }

        public static bool TryReadSequence(string line, out uint sequence)
        {
            return TryReadSequence(line, 0, line.Length, out sequence);
        }

        public static string WriteResponse(Response response)
        {
            return WriteResponse(response, Minor);
        }

        /// <summary>
        /// The response at the program's minor <paramref name="minor"/>; an <c>Error</c> naming the item when that
        /// minor lacks part of it.
        /// </summary>
        public static string WriteResponse(Response response, ushort minor)
        {
            var writer = new TermbaseWriter { Minor = minor };
            try
            {
                ResponseCodec.Write(writer, response);
            }
            catch (EncodeException error)
            {
                writer = new TermbaseWriter { Minor = minor };
                ResponseCodec.Write(
                    writer,
                    new Response.Error("terminal extension: " + error.Message)
                );
            }
            return CreateResponseLine(minor, writer);
        }

        public static bool TryReadMinor(string line, out ushort minor)
        {
            minor = 0;
            if (!FindBody(line, 0, line.Length, out int bodyStart, out int bodyEnd))
            {
                return false;
            }
            int end = bodyStart;
            while (end < bodyEnd && line[end] >= '0' && line[end] <= '9')
            {
                end++;
            }
            return end > bodyStart
                && end < bodyEnd
                && (line[end] == ',' || line[end] == Separator)
                && ushort.TryParse(
                    line.Substring(bodyStart, end - bodyStart),
                    NumberStyles.None,
                    CultureInfo.InvariantCulture,
                    out minor
                );
        }

        public static Response? ReadResponse(string line)
        {
            if (!FindBody(line, 0, line.Length, out int bodyStart, out int bodyEnd))
            {
                return null;
            }

            string body = line.Substring(bodyStart, bodyEnd - bodyStart);
            TermbaseReader reader = Open(body, ResponseLayout, out ulong[] header);
            if (header.Length != 2 && header.Length != 3)
            {
                throw CreateHeaderError(GetHeader(body), ResponseLayout);
            }
            if (header[0] != NoCompression)
            {
                throw CreateCompressionError(header[0]);
            }
            if (header.Length != 2)
            {
                throw CreateHeaderLengthError(header[0], ResponseHeaderCount);
            }
            ulong count = header[1];
            if (count != 1)
            {
                throw new TerminalCommandException(
                    $"a response line carries 1 response, not {count.ToString(CultureInfo.InvariantCulture)}"
                );
            }
            try
            {
                Response response = ResponseCodec.Read(reader);
                reader.VerifyEnd();
                return response;
            }
            catch (DecodeException error)
            {
                throw CreateEncodingError(error);
            }
            catch (FieldException error)
            {
                throw CreateFieldError(error);
            }
        }

        /// <summary>Without the failing command, the command the error names.</summary>
        public static string DescribeFailure(
            int index,
            Command? command,
            TerminalCommandException error
        )
        {
            string? name = command == null ? error.Command : GetName(command);
            string location =
                name == null
                    ? $"terminal extension: command {index}"
                    : $"terminal extension: command {index} ({name})";
            return location + ": " + error.Message;
        }

        public static string GetName(Command command)
        {
            return Names[GetIndex(command)];
        }

        public static string? FindName(uint index)
        {
            return index < Names.Length ? Names[index] : null;
        }

        public static uint GetIndex(Command command)
        {
            switch (command)
            {
                case Command.Hello _:
                    return 0;
                case Command.Size _:
                    return 1;
                case Command.TextSize _:
                    return 2;
                case Command.Resize _:
                    return 3;
                case Command.Maximize _:
                    return 4;
                case Command.Restore _:
                    return 5;
                case Command.Move _:
                    return 6;
                case Command.Title _:
                    return 7;
                case Command.Dock _:
                    return 8;
                case Command.RemoveLines _:
                    return 9;
                case Command.ReplaceLine _:
                    return 10;
                case Command.ScrollLock _:
                    return 11;
                case Command.Begin _:
                    return 12;
                case Command.Commit _:
                    return 13;
                case Command.Palette _:
                    return 14;
                case Command.Image _:
                    return 15;
                case Command.Frame _:
                    return 16;
                case Command.Patch _:
                    return 17;
                case Command.Fill _:
                    return 18;
                case Command.Blit _:
                    return 19;
                case Command.ColumnBatch _:
                    return 20;
                case Command.SpanBatch _:
                    return 21;
                case Command.LineBatch _:
                    return 22;
                case Command.DestroyImage _:
                    return 23;
                case Command.Scene _:
                    return 24;
                case Command.SceneArea _:
                    return 25;
                case Command.Camera _:
                    return 26;
                case Command.Show _:
                    return 27;
                case Command.DestroyScene _:
                    return 28;
                case Command.Sprite _:
                    return 29;
                case Command.Rectangle _:
                    return 30;
                case Command.Circle _:
                    return 31;
                case Command.Polygon _:
                    return 32;
                case Command.Segment _:
                    return 33;
                case Command.Text _:
                    return 34;
                case Command.Tilemap _:
                    return 35;
                case Command.Place _:
                    return 36;
                case Command.Rotate _:
                    return 37;
                case Command.Scale _:
                    return 38;
                case Command.Order _:
                    return 39;
                case Command.Tint _:
                    return 40;
                case Command.Visibility _:
                    return 41;
                case Command.SetSprite _:
                    return 42;
                case Command.SetText _:
                    return 43;
                case Command.SetTiles _:
                    return 44;
                case Command.DestroyObject _:
                    return 45;
                case Command.Fade _:
                    return 46;
                case Command.Flash _:
                    return 47;
                case Command.LevelCamera _:
                    return 48;
                case Command.Wall _:
                    return 49;
                case Command.Plane _:
                    return 50;
                case Command.Billboard _:
                    return 51;
                case Command.Background _:
                    return 52;
                case Command.Light _:
                    return 53;
                case Command.PlaceBatch _:
                    return 54;
                case Command.LevelPlaceBatch _:
                    return 55;
                case Command.Mesh _:
                    return 56;
                case Command.SpacePlaceBatch _:
                    return 57;
                case Command.Pivot _:
                    return 58;
                case Command.ShadedImage _:
                    return 59;
                case Command.ImageOffset _:
                    return 60;
                case Command.Layer _:
                    return 61;
                case Command.Scroll _:
                    return 62;
                case Command.SetSnapshotSections _:
                    return 63;
                default:
                    throw new ArgumentException("unknown command", nameof(command));
            }
        }

        private static List<Result> ReadTermbaseCommands(ulong count, TermbaseReader reader)
        {
            var results = new List<Result>((int)Math.Min(count, (ulong)reader.UnreadValues));
            for (ulong index = 0; index < count; index++)
            {
                try
                {
                    results.Add(new Result(CommandCodec.Read(reader)));
                }
                catch (DecodeException error)
                {
                    results.Add(new Result(CreateEncodingError(error)));
                    return results;
                }
                catch (FieldException error)
                {
                    results.Add(new Result(CreateFieldError(error)));
                    return results;
                }
            }

            try
            {
                reader.VerifyEnd();
            }
            catch (FieldException error)
            {
                results.Add(new Result(CreateFieldError(error)));
            }
            return results;
        }

        private static List<Result> ReadCompressedCommands(
            ulong compression,
            ulong count,
            ulong byteCount,
            TermbaseReader reader
        )
        {
            var results = new List<Result>();
            try
            {
                byte[] bytes = Inflate(ReadDeflateStream(byteCount, reader));
                if (compression == ImageCompression)
                {
                    ReadImageBatch(count, bytes, results);
                }
                else
                {
                    ReadBinaryCommands(count, bytes, reader.Minor, results);
                }
            }
            catch (TerminalCommandException error)
            {
                results.Add(new Result(error));
            }
            catch (DecodeException error)
            {
                results.Add(
                    new Result(
                        new TerminalCommandException(
                            "the compressed batch isn't valid binary data: " + error.Message
                        )
                    )
                );
            }
            return results;
        }

        private static void ReadImageBatch(ulong count, byte[] bytes, List<Result> results)
        {
            var reader = new ImageBatchReader(bytes);
            VerifyCount(count, reader.ReadU32());
            for (ulong index = 0; index < count; index++)
            {
                results.Add(new Result(reader.ReadImage()));
            }
            reader.VerifyEnd();
        }

        private static void ReadBinaryCommands(
            ulong count,
            byte[] bytes,
            ushort minor,
            List<Result> results
        )
        {
            var reader = new Typeport.Typecast.Binary.Read.BinaryReader(bytes) { Minor = minor };
            VerifyCount(count, (ulong)reader.ReadLength());
            for (ulong index = 0; index < count; index++)
            {
                results.Add(new Result(CommandCodec.Read(reader)));
            }
            reader.VerifyEnd();
        }

        private static void VerifyCount(ulong count, ulong batchCount)
        {
            if (batchCount != count)
            {
                throw new TerminalCommandException(
                    $"the header names {count.ToString(CultureInfo.InvariantCulture)} commands; the compressed batch has {batchCount.ToString(CultureInfo.InvariantCulture)}"
                );
            }
        }

        private static byte[] ReadDeflateStream(ulong byteCount, TermbaseReader reader)
        {
            if (reader.UnreadValues > 0)
            {
                throw new TerminalCommandException(
                    "a compressed batch has no numbers after its header"
                );
            }
            try
            {
                byte[] deflateStream = reader.ReadPackedBytes(
                    (int)Math.Min(byteCount, int.MaxValue)
                );
                reader.VerifyEnd();
                return deflateStream;
            }
            catch (DecodeException error)
            {
                throw CreateEncodingError(error);
            }
            catch (FieldException error)
            {
                throw CreateFieldError(error);
            }
        }

        private static byte[] Inflate(byte[] deflateStream)
        {
            using var output = new MemoryStream();
            try
            {
                using var deflate = new DeflateStream(
                    new MemoryStream(deflateStream),
                    CompressionMode.Decompress
                );
                var buffer = new byte[81920];
                int read;
                while ((read = deflate.Read(buffer, 0, buffer.Length)) > 0)
                {
                    if (output.Length + read > InflatedLimit)
                    {
                        throw new TerminalCommandException(
                            $"the compressed batch inflates to more than {InflatedLimit} bytes"
                        );
                    }
                    output.Write(buffer, 0, read);
                }
            }
            catch (InvalidDataException)
            {
                throw new TerminalCommandException("the compressed batch isn't valid DEFLATE data");
            }
            return output.ToArray();
        }

        private static string CreateResponseLine(ushort minor, TermbaseWriter writer)
        {
            return Prefix
                + minor.ToString(CultureInfo.InvariantCulture)
                + ","
                + NoCompression.ToString(CultureInfo.InvariantCulture)
                + ",1"
                + Separator
                + writer.Values
                + Separator
                + writer.Buffer
                + Suffix;
        }

        private static TermbaseReader Open(string body, string layout, out ulong[] header)
        {
            int valuesStart = body.IndexOf(Separator);
            int bufferStart = valuesStart < 0 ? -1 : body.IndexOf(Separator, valuesStart + 1);
            if (bufferStart < 0)
            {
                throw new TerminalCommandException(
                    "the line isn't a header, numbers and strings separated by `|`"
                );
            }

            string headerText = body.Substring(0, valuesStart);
            string[] texts = headerText.Split(',');
            var parts = new ulong[texts.Length];
            for (int index = 0; index < texts.Length; index++)
            {
                if (
                    !IsDecimal(texts[index])
                    || !ulong.TryParse(
                        texts[index],
                        NumberStyles.None,
                        CultureInfo.InvariantCulture,
                        out parts[index]
                    )
                )
                {
                    throw CreateHeaderError(headerText, layout);
                }
            }
            if (parts.Length < 2)
            {
                throw CreateHeaderError(headerText, layout);
            }
            if (parts[0] > Minor)
            {
                throw new TerminalCommandException(
                    $"the line is written with terminal-extension 1.{parts[0]}; this terminal reads up to 1.{Minor}"
                );
            }

            ulong minor = parts[0];
            header = new ulong[parts.Length - 1];
            Array.Copy(parts, 1, header, 0, header.Length);
            return new TermbaseReader(
                body.Substring(valuesStart + 1, bufferStart - valuesStart - 1),
                body.Substring(bufferStart + 1)
            )
            {
                Minor = (ushort)minor,
            };
        }

        private static bool IsDecimal(string text)
        {
            if (text.Length == 0)
            {
                return false;
            }
            foreach (char character in text)
            {
                if (character < '0' || character > '9')
                {
                    return false;
                }
            }
            return true;
        }

        private static string GetHeader(string body)
        {
            int end = body.IndexOf(Separator);
            return end < 0 ? body : body.Substring(0, end);
        }

        private static TerminalCommandException CreateHeaderError(string header, string layout)
        {
            return new TerminalCommandException($"the header \"{header}\" isn't {layout}");
        }

        private static TerminalCommandException CreateHeaderLengthError(
            ulong compression,
            int headerCount
        )
        {
            int count = compression == NoCompression ? headerCount : headerCount + 1;
            return new TerminalCommandException(
                $"a header with compression {compression.ToString(CultureInfo.InvariantCulture)} has {count.ToString(CultureInfo.InvariantCulture)} numbers"
            );
        }

        private static TerminalCommandException CreateCompressionError(ulong compression)
        {
            return new TerminalCommandException(
                $"compression {compression} isn't 0 (none), 1 (packed images) or 2 (DEFLATE)"
            );
        }

        private static TerminalCommandException CreateFieldError(FieldException error)
        {
            return new TerminalCommandException(
                error.Message,
                error.Variant == null ? null : FindName(error.Variant.Value)
            );
        }

        private static TerminalCommandException CreateEncodingError(DecodeException error)
        {
            return new TerminalCommandException(
                "the line isn't valid termbase text: " + error.Message
            );
        }

        private static bool FindBody(
            string text,
            int start,
            int end,
            out int bodyStart,
            out int bodyEnd
        )
        {
            bodyStart = 0;
            bodyEnd = 0;
            if (
                end - start < Prefix.Length + 1
                || text[end - 1] != Suffix
                || string.CompareOrdinal(text, start, Prefix, 0, Prefix.Length) != 0
            )
            {
                return false;
            }
            bodyStart = start + Prefix.Length;
            bodyEnd = end - 1;
            return true;
        }
    }
}
