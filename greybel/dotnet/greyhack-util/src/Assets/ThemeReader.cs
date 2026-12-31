using System.Globalization;
using System.Text.Json.Nodes;
using System.Xml.Linq;

namespace GreyHackUtil.Assets;

internal static class ThemeReader
{
    public static JsonObject Read(GameData game)
    {
        string text = TextMeshExtractor.Decode(
            WorldExtractor.ReadContents(game.GetResources("textfiles/defaulttheme").First())
        );
        XElement root =
            XDocument.Parse(text).Root
            ?? throw new InvalidDataException("the default theme is empty");
        var theme = new JsonObject();
        foreach (XElement color in root.Elements())
        {
            var channels = new JsonObject();
            foreach (string channel in new[] { "r", "g", "b", "a" })
            {
                string value =
                    color.Element(channel)?.Value
                    ?? throw new InvalidDataException(
                        $"the default theme's {color.Name.LocalName} has no {channel}"
                    );
                channels[channel] = int.Parse(value, CultureInfo.InvariantCulture);
            }
            theme[color.Name.LocalName] = channels;
        }
        return theme;
    }
}
