using System.Text;

namespace GreyHackUtil.Protocol;

public sealed class CodeWriter(string indentation = "    ")
{
    private readonly StringBuilder output = new();
    private int depth;

    public void WriteLine(string text = "")
    {
        if (text.Length > 0)
        {
            for (int i = 0; i < depth; i++)
            {
                output.Append(indentation);
            }
            output.Append(text);
        }
        output.Append('\n');
    }

    /// <summary>
    /// Writes <paramref name="text"/> as `///` lines of at most <paramref name="width"/> columns; a line break
    /// in the text starts a new line.
    /// </summary>
    public void WriteDoc(string text, int width)
    {
        int room = width - depth * indentation.Length - "/// ".Length;
        foreach (string paragraph in text.Split('\n'))
        {
            var line = new StringBuilder();
            foreach (string word in paragraph.Split(' ', StringSplitOptions.RemoveEmptyEntries))
            {
                if (line.Length > 0 && line.Length + 1 + word.Length > room)
                {
                    WriteLine($"/// {line}");
                    line.Clear();
                }
                line.Append(line.Length > 0 ? " " : "").Append(word);
            }
            WriteLine(line.Length > 0 ? $"/// {line}" : "///");
        }
    }

    public IDisposable OpenBlock(string open, string close)
    {
        WriteLine(open);
        depth++;
        return new Closer(() =>
        {
            depth--;
            WriteLine(close);
        });
    }

    public override string ToString() => output.ToString();

    private sealed class Closer(Action close) : IDisposable
    {
        public void Dispose() => close();
    }
}
