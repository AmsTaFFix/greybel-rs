using System.Collections.Generic;
using System.Text;

namespace GreyHackTestSupport.Plugin.Bridge.Scripts;

internal sealed class Output
{
    private readonly StringBuilder text = new StringBuilder();

    public readonly List<OutputEvent> Events = new List<OutputEvent>();

    /// <summary>Set even by a print producing only empty lines.</summary>
    private bool hasLines;

    public void Print(string line, bool replace)
    {
        Events.Add(new OutputEvent { Text = line, Replace = replace });
        if (replace)
        {
            text.Clear();
        }
        else if (hasLines)
        {
            text.Append('\n');
        }

        text.Append(line);
        hasLines = true;
    }

    public void Clear()
    {
        Events.Add(new OutputEvent { Clear = true });
        text.Clear();
        hasLines = false;
    }

    public override string ToString()
    {
        return text.ToString();
    }
}

internal sealed class OutputEvent
{
    public string Text;
    public bool Replace;
    public bool Clear;
}
