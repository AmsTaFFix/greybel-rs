using System;
using System.Collections.Generic;

namespace GreyHackMessageHook.TerminalExtension
{
    /// <summary>
    /// Removes the lines in which bash rejected a response line as a command: a snapshot or a request's response that
    /// reached the server after the program ended became bash's input, which prints it followed by
    /// <c>: command not found</c>.
    /// </summary>
    public static class ResponseRejectionFilter
    {
        public static string Remove(string text)
        {
            if (text.IndexOf(CommandBatch.Prefix, StringComparison.Ordinal) < 0)
            {
                return null;
            }
            string[] lines = text.Split('\n');
            var visibleLines = new List<string>(lines.Length);
            foreach (string line in lines)
            {
                if (!IsRejection(line))
                {
                    visibleLines.Add(line);
                }
            }
            return visibleLines.Count == lines.Length ? null : string.Join("\n", visibleLines);
        }

        private static bool IsRejection(string line)
        {
            string responseLine = CommandBatch.FindPromptLine(line);
            if (responseLine == null || responseLine.Length == line.Length)
            {
                return false;
            }
            try
            {
                return CommandBatch.ReadResponse(responseLine) != null;
            }
            catch (TerminalCommandException)
            {
                return false;
            }
        }
    }
}
