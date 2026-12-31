using System;
using System.Collections.Generic;

namespace GreyHackMessageHook.TerminalExtension
{
    public readonly struct TerminalSegment
    {
        public readonly string Text;
        public readonly Command Command;
        public readonly int Index;

        public TerminalSegment(string text, Command command, int index = 0)
        {
            Text = text;
            Command = command;
            Index = index;
        }
    }

    public sealed class TerminalOutput
    {
        public readonly List<TerminalSegment> Segments = new List<TerminalSegment>();

        /// <summary>
        /// The index in <see cref="Segments"/> where each command line's segments start, in order; a line without
        /// commands has the index of the segment after it.
        /// </summary>
        public readonly List<int> BatchStarts = new List<int>();

        /// <summary>Sequence numbers aligned with <see cref="BatchStarts"/>; 0 means no sequence check.</summary>
        public readonly List<uint> BatchSequences = new List<uint>();

        public bool HasCommandLines { get; private set; }

        public int CommandCharacterCount { get; private set; }

        public int ShowCount { get; private set; }

        public static bool HasCommandLine(string text)
        {
            return text.IndexOf(CommandBatch.Prefix, StringComparison.Ordinal) >= 0;
        }

        public static string ToSingleLine(string text)
        {
            return text.Replace("\r\n", " ").Replace('\r', ' ').Replace('\n', ' ');
        }

        public static TerminalOutput Split(string text, bool measure)
        {
            var output = new TerminalOutput();
            if (!HasCommandLine(text))
            {
                output.Segments.Add(new TerminalSegment(text, null));
                return output;
            }

            int textStart = -1;
            int textEnd = 0;
            int lineStart = 0;
            while (lineStart <= text.Length)
            {
                int separator = text.IndexOf('\n', lineStart);
                int lineEnd = separator < 0 ? text.Length : separator;
                List<CommandBatch.Result> results = CommandBatch.ReadCommands(
                    text,
                    lineStart,
                    lineEnd
                );
                if (results == null)
                {
                    if (textStart < 0)
                    {
                        textStart = lineStart;
                    }
                    textEnd = lineEnd;
                }
                else
                {
                    output.AddText(text, ref textStart, textEnd);
                    output.HasCommandLines = true;
                    output.BatchStarts.Add(output.Segments.Count);
                    CommandBatch.TryReadSequence(text, lineStart, lineEnd, out uint sequence);
                    output.BatchSequences.Add(sequence);
                    if (measure)
                    {
                        output.CommandCharacterCount += lineEnd - lineStart;
                    }
                    for (int index = 0; index < results.Count; index++)
                    {
                        CommandBatch.Result result = results[index];
                        if (measure && result.Command is Command.Show)
                        {
                            output.ShowCount++;
                        }
                        output.Segments.Add(
                            result.Command == null
                                ? new TerminalSegment(
                                    CommandBatch.DescribeFailure(index, null, result.Error),
                                    null
                                )
                                : new TerminalSegment(null, result.Command, index)
                        );
                    }
                }
                if (separator < 0)
                {
                    break;
                }
                lineStart = separator + 1;
            }
            output.AddText(text, ref textStart, textEnd);
            return output;
        }

        private void AddText(string text, ref int start, int end)
        {
            if (start < 0)
            {
                return;
            }
            Segments.Add(new TerminalSegment(text.Substring(start, end - start), null));
            start = -1;
        }
    }
}
