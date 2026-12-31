using System.Text.Json.Nodes;

namespace GreyHackUtil.Assets;

/// <summary>
/// What each theme key colours in a script window, from <c>Ventana.SetColors</c>, the <c>uDialog</c> colour setters
/// with <c>UpdateButtonColors</c>, and <c>ScriptWindow.SetColors</c>. The window applies them when it starts and after
/// every batch of added widgets. Input, password and text area fields, labels, lists, progress bars, rows and columns
/// retain their prefab colours: <c>ScriptWindow</c> never calls <c>SetColorInputFields</c>.
/// </summary>
internal static class ThemeTargetTable
{
    /// <param name="Key">A theme key, or <c>white</c> / <c>clear</c> for a fixed colour.</param>
    /// <param name="Prefab"><c>window</c> or a widget type.</param>
    /// <param name="Condition">
    /// <c>always</c>; <c>local</c>/<c>remote</c> for a window of a local or remote terminal; <c>user</c>/<c>root</c>
    /// for the active user; <c>themed</c>/<c>custom</c> for a widget without or with the <c>IgnoreTheme</c> tag that
    /// <c>set_color</c> gives it.
    /// </param>
    /// <param name="Alpha">Replaces the key's alpha.</param>
    private sealed record Target(
        string Key,
        string Prefab,
        string Path,
        string Component,
        string Property,
        string Condition = "always",
        float? Alpha = null
    );

    private const string Title = "Dialog/Container/Title";
    private const string TitleButtons = Title + "/Button Container";

    private static readonly string[] WindowButtons =
    [
        TitleButtons + "/Minimize Button",
        TitleButtons + "/Maximize Button",
        TitleButtons + "/Close Button",
    ];

    private static IEnumerable<Target> GetScrollbar(string prefab, string path) =>
        [
            new("scrollForeground", prefab, path, "Scrollbar", "colors.normalColor"),
            new("scrollForeground", prefab, path, "Scrollbar", "colors.pressedColor"),
            new("scrollHighlight", prefab, path, "Scrollbar", "colors.highlightedColor"),
            new("scrollBackground", prefab, path, "Image", "color"),
        ];

    private static IEnumerable<Target> GetTargets() =>
        [
            new("title", "window", Title, "Image", "color", "local"),
            new("remoteConnection", "window", Title, "Image", "color", "remote"),
            new("titleText", "window", Title + "/Title Text", "Text", "color"),
            new("clear", "window", Title + "/Title Text", "Shadow", "effectColor"),
            new("clear", "window", Title + "/Title Text", "Outline", "effectColor"),
            new("window_background", "window", "Dialog/Container", "Image", "color"),
            new("window_background", "window", "Dialog/Container/Viewport", "Image", "color"),
            new("outline", "window", "Dialog/Outline", "Image", "color", "user"),
            new("outline_root", "window", "Dialog/Outline", "Image", "color", "root"),
            .. WindowButtons.SelectMany<string, Target>(button =>
                [
                    new("title_buttons", "window", button, "Button", "colors.normalColor"),
                    new("buttonsHighlight", "window", button, "Button", "colors.highlightedColor"),
                    new("buttons_background", "window", button, "Button", "colors.pressedColor"),
                    new(
                        "buttons_background",
                        "window",
                        button,
                        "Button",
                        "colors.disabledColor",
                        Alpha: 0.5f
                    ),
                    new("white", "window", button, "Image", "color"),
                ]
            ),
            new(
                "title_buttons_foreground",
                "window",
                WindowButtons[0] + "/Text",
                "TextMeshProUGUI",
                "fontColor"
            ),
            new(
                "title_buttons_foreground",
                "window",
                WindowButtons[1] + "/Image",
                "Image",
                "color"
            ),
            new(
                "title_buttons_foreground",
                "window",
                WindowButtons[2] + "/Text",
                "TextMeshProUGUI",
                "fontColor"
            ),
            .. GetScrollbar("window", "Dialog/Container/Viewport/Scroll View/Scrollbar"),
            new("buttons_background", "Button", "", "Button", "colors.normalColor", "themed"),
            new("buttonsHighlight", "Button", "", "Button", "colors.highlightedColor", "themed"),
            new("buttons_background", "Button", "", "Button", "colors.pressedColor", "themed"),
            new("buttonsHighlight", "Button", "", "Button", "colors.selectedColor", "themed"),
            new(
                "buttons_background",
                "Button",
                "",
                "Button",
                "colors.disabledColor",
                "themed",
                0.5f
            ),
            new("white", "Button", "", "Image", "color", "themed"),
            new("buttons_text", "Button", "Text", "TextMeshProUGUI", "fontColor"),
            new("dropdown_highlight", "Checkbox", "", "Toggle", "colors.selectedColor", "themed"),
            new("buttons_text", "Checkbox", "Label", "TextMeshProUGUI", "fontColor", "custom"),
            new("dropdown_foreground", "Dropdown", "", "TMP_Dropdown", "colors.normalColor"),
            new("dropdown_foreground", "Dropdown", "", "TMP_Dropdown", "colors.highlightedColor"),
            new("dropdown_foreground", "Dropdown", "", "TMP_Dropdown", "colors.pressedColor"),
            new(
                "dropdown_highlight",
                "Dropdown",
                "",
                "TMP_Dropdown",
                "colors.selectedColor",
                "themed"
            ),
            new("dropdown_background", "Dropdown", "Template", "Image", "color"),
            new("dropdown_text", "Dropdown", "Label", "TextMeshProUGUI", "fontColor"),
            new(
                "dropdown_text",
                "Dropdown",
                "Template/Viewport/Content/Item/Item Label",
                "TextMeshProUGUI",
                "fontColor"
            ),
            new(
                "dropdown_background",
                "Dropdown",
                "Template/Viewport/Content/Item",
                "Toggle",
                "colors.normalColor"
            ),
            new(
                "dropdown_highlight",
                "Dropdown",
                "Template/Viewport/Content/Item",
                "Toggle",
                "colors.highlightedColor"
            ),
            new(
                "dropdown_background",
                "Dropdown",
                "Template/Viewport/Content/Item",
                "Toggle",
                "colors.pressedColor"
            ),
            new(
                "dropdown_highlight",
                "Dropdown",
                "Template/Viewport/Content/Item",
                "Toggle",
                "colors.selectedColor"
            ),
            .. GetScrollbar("Dropdown", "Template/Scrollbar"),
            .. GetScrollbar("List", "Scrollbar"),
            .. GetScrollbar("TextArea", "Scrollbar"),
        ];

    public static JsonArray Check(JsonObject setup)
    {
        var targets = new JsonArray();
        JsonObject theme = setup["theme"]!.AsObject();
        foreach (Target target in GetTargets())
        {
            if (target.Key is not ("white" or "clear") && !theme.ContainsKey(target.Key))
            {
                throw new InvalidDataException($"the default theme has no {target.Key}");
            }
            JsonNode? prefab =
                target.Prefab == "window"
                    ? setup["window"]
                    : setup["widgets"]!
                        .AsArray()
                        .FirstOrDefault(widget => (string?)widget!["type"] == target.Prefab)
                        ?["prefab"];
            JsonNode? node = FindNode(prefab, target.Path);
            JsonNode? component = node?["components"]?[target.Component];
            if (component == null || FindProperty(component, target.Property) == null)
            {
                throw new InvalidDataException(
                    $"the {target.Prefab} prefab has no {target.Component}.{target.Property} at \"{target.Path}\" for the theme's {target.Key}"
                );
            }
            var entry = new JsonObject
            {
                ["key"] = target.Key,
                ["prefab"] = target.Prefab,
                ["path"] = target.Path,
                ["component"] = target.Component,
                ["property"] = target.Property,
                ["condition"] = target.Condition,
            };
            if (target.Alpha is { } alpha)
            {
                entry["alpha"] = alpha;
            }
            targets.Add(entry);
        }
        return targets;
    }

    private static JsonNode? FindNode(JsonNode? root, string path)
    {
        JsonNode? node = root;
        foreach (string name in path.Length == 0 ? [] : path.Split('/'))
        {
            node = node
                ?["children"]?.AsArray()
                .FirstOrDefault(child => (string?)child!["name"] == name);
        }
        return node;
    }

    private static JsonNode? FindProperty(JsonNode component, string property)
    {
        JsonNode? value = component;
        foreach (string name in property.Split('.'))
        {
            value = value?[name];
        }
        return value;
    }
}
