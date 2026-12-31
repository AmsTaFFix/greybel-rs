using System.Text.Encodings.Web;
using System.Text.Json;
using System.Text.Json.Nodes;
using AssetsTools.NET;
using AssetsTools.NET.Extra;
using static GreyHackUtil.Assets.AssetFieldReader;

namespace GreyHackUtil.Assets;

/// <summary>The output excludes sprite, texture and font assets.</summary>
internal sealed class ScriptWindowExtractor(GameData game, ManagedFieldReader fieldReader)
{
    public const string FileName = "script-window.json";

    private const string WindowPrefab = "ScriptWindow";

    /// <summary>Indexed by <c>ScriptGui.GuiWidgetType</c>.</summary>
    private static readonly string[] WidgetTypes =
    [
        "Label",
        "Button",
        "Input",
        "Password",
        "Checkbox",
        "Dropdown",
        "List",
        "Progress",
        "Row",
        "Column",
        "TextArea",
    ];

    private static readonly string[] SelectableFields =
    [
        "m_Enabled",
        "m_Navigation",
        "m_Transition",
        "m_Colors",
        "m_Interactable",
        "m_TargetGraphic",
    ];

    private static readonly string[] LayoutGroupFields =
    [
        "m_Enabled",
        "m_Padding",
        "m_ChildAlignment",
        "m_Spacing",
        "m_ChildForceExpandWidth",
        "m_ChildForceExpandHeight",
        "m_ChildControlWidth",
        "m_ChildControlHeight",
        "m_ChildScaleWidth",
        "m_ChildScaleHeight",
        "m_ReverseArrangement",
    ];

    private static readonly string[] EffectFields =
    [
        "m_Enabled",
        "m_EffectColor",
        "m_EffectDistance",
        "m_UseGraphicAlpha",
    ];

    private static readonly Dictionary<string, string[]> ComponentFields = new()
    {
        ["Image"] =
        [
            "m_Enabled",
            "m_Color",
            "m_RaycastTarget",
            "m_Maskable",
            "m_Sprite",
            "m_Type",
            "m_PreserveAspect",
            "m_FillCenter",
            "m_FillMethod",
            "m_FillAmount",
            "m_FillClockwise",
            "m_FillOrigin",
            "m_UseSpriteMesh",
            "m_PixelsPerUnitMultiplier",
        ],
        ["LayoutElement"] =
        [
            "m_Enabled",
            "m_IgnoreLayout",
            "m_MinWidth",
            "m_MinHeight",
            "m_PreferredWidth",
            "m_PreferredHeight",
            "m_FlexibleWidth",
            "m_FlexibleHeight",
            "m_LayoutPriority",
        ],
        ["HorizontalLayoutGroup"] = LayoutGroupFields,
        ["VerticalLayoutGroup"] = LayoutGroupFields,
        ["ContentSizeFitter"] = ["m_Enabled", "m_HorizontalFit", "m_VerticalFit"],
        ["CanvasGroup"] =
        [
            "m_Enabled",
            "m_Alpha",
            "m_Interactable",
            "m_BlocksRaycasts",
            "m_IgnoreParentGroups",
        ],
        ["RectMask2D"] = ["m_Enabled", "m_Padding", "m_Softness"],
        ["Mask"] = ["m_Enabled", "m_ShowMaskGraphic"],
        ["ToggleGroup"] = ["m_Enabled", "m_AllowSwitchOff"],
        ["TextMeshProUGUI"] =
        [
            "m_Enabled",
            "m_text",
            "m_fontAsset",
            "m_fontColor",
            "m_RaycastTarget",
            "m_fontSize",
            "m_fontWeight",
            "m_enableAutoSizing",
            "m_fontSizeMin",
            "m_fontSizeMax",
            "m_fontStyle",
            "m_HorizontalAlignment",
            "m_VerticalAlignment",
            "m_characterSpacing",
            "m_wordSpacing",
            "m_lineSpacing",
            "m_lineSpacingMax",
            "m_paragraphSpacing",
            "m_charWidthMaxAdj",
            "m_enableWordWrapping",
            "m_wordWrappingRatios",
            "m_overflowMode",
            "m_enableKerning",
            "m_enableExtraPadding",
            "m_isRichText",
            "m_parseCtrlCharacters",
            "m_isRightToLeft",
            "m_overrideHtmlColors",
            "m_useMaxVisibleDescender",
            "m_margin",
        ],
        ["Text"] = ["m_Enabled", "m_Color", "m_RaycastTarget", "m_FontData", "m_Text"],
        ["Shadow"] = EffectFields,
        ["Outline"] = EffectFields,
        ["Button"] = [.. SelectableFields, "m_OnClick"],
        ["Toggle"] =
        [
            .. SelectableFields,
            "toggleTransition",
            "graphic",
            "m_Group",
            "onValueChanged",
            "m_IsOn",
        ],
        ["TMP_InputField"] =
        [
            .. SelectableFields,
            "m_TextViewport",
            "m_TextComponent",
            "m_Placeholder",
            "m_VerticalScrollbar",
            "m_ScrollSensitivity",
            "m_ContentType",
            "m_InputType",
            "m_AsteriskChar",
            "m_KeyboardType",
            "m_LineType",
            "m_CharacterValidation",
            "m_RegexValue",
            "m_GlobalPointSize",
            "m_CharacterLimit",
            "m_OnEndEdit",
            "m_OnSubmit",
            "m_OnSelect",
            "m_OnDeselect",
            "m_OnValueChanged",
            "m_CaretColor",
            "m_CustomCaretColor",
            "m_SelectionColor",
            "m_Text",
            "m_CaretBlinkRate",
            "m_CaretWidth",
            "m_ReadOnly",
            "m_RichText",
            "m_OnFocusSelectAll",
            "m_ResetOnDeActivation",
            "m_RestoreOriginalTextOnEscape",
            "m_isRichTextEditingAllowed",
            "m_LineLimit",
        ],
        ["TMP_Dropdown"] =
        [
            .. SelectableFields,
            "m_Template",
            "m_CaptionText",
            "m_CaptionImage",
            "m_Placeholder",
            "m_ItemText",
            "m_ItemImage",
            "m_Value",
            "m_OnValueChanged",
            "m_AlphaFadeSpeed",
        ],
        ["Slider"] =
        [
            .. SelectableFields,
            "m_FillRect",
            "m_HandleRect",
            "m_Direction",
            "m_MinValue",
            "m_MaxValue",
            "m_WholeNumbers",
            "m_Value",
            "m_OnValueChanged",
        ],
        ["Scrollbar"] =
        [
            .. SelectableFields,
            "m_HandleRect",
            "m_Direction",
            "m_Value",
            "m_Size",
            "m_NumberOfSteps",
            "m_OnValueChanged",
        ],
        ["ScrollRect"] =
        [
            "m_Enabled",
            "m_Content",
            "m_Horizontal",
            "m_Vertical",
            "m_MovementType",
            "m_Elasticity",
            "m_Inertia",
            "m_DecelerationRate",
            "m_ScrollSensitivity",
            "m_Viewport",
            "m_HorizontalScrollbar",
            "m_VerticalScrollbar",
            "m_HorizontalScrollbarVisibility",
            "m_VerticalScrollbarVisibility",
            "m_HorizontalScrollbarSpacing",
            "m_VerticalScrollbarSpacing",
            "m_OnValueChanged",
        ],
        ["ScriptWidget"] =
        [
            "label",
            "input",
            "toggle",
            "dropdown",
            "progress",
            "listItem",
            "focus",
            "group",
            "background",
        ],
        ["ScriptWindow"] = ["ignoreTheme", "content"],
        ["uDialog"] =
        [
            "ShowTitle",
            "ShowTitleCloseButton",
            "ShowTitleMinimizeButton",
            "ShowTitleMaximizeButton",
            "_ShowButtons",
            "OutlineMode",
            "TitleFontSettings",
            "_Color_TitleBackground",
            "_Color_TitleText",
            "_Color_TitleTextEffect",
            "_Color_ViewportBackground",
            "_Color_ButtonCloseBackground",
            "_Color_ButtonsBarForeground",
            "_Color_ButtonImage",
            "_Color_ButtonBackground",
            "_Color_ButtonHighlight",
            "_Color_ButtonText",
            "_Color_Glow",
            "_Color_Shadow",
            "AllowDraggingViaTitle",
            "AllowDraggingViaDialog",
            "RestrictToParentBounds",
            "AllowResizeFromLeft",
            "AllowResizeFromRight",
            "AllowResizeFromBottom",
            "MinSize",
            "MaxSize",
            "FocusOnClick",
            "FocusOnShow",
            "GO_Container",
            "GO_Title",
            "GO_TitleCloseButton",
            "GO_TitleMinimizeButton",
            "GO_TitleMaximizeButton",
            "GO_TitleText",
            "GO_Viewport",
            "GO_Outline",
            "GO_Content",
        ],
    };

    private static readonly HashSet<string> FieldExclusions =
    [
        "m_GameObject",
        "m_Script",
        "m_Name",
        "m_EditorHideFlags",
        "m_EditorClassIdentifier",
        "m_ObjectHideFlags",
        "m_CorrespondingSourceObject",
        "m_PrefabInstance",
        "m_PrefabAsset",
        "m_WrapAround",
        "m_SelectOnUp",
        "m_SelectOnDown",
        "m_SelectOnLeft",
        "m_SelectOnRight",
    ];

    private static readonly JsonSerializerOptions Options = new()
    {
        WriteIndented = true,
        IndentSize = 1,
        Encoder = JavaScriptEncoder.UnsafeRelaxedJsonEscaping,
    };

    private readonly Dictionary<(string File, long PathId), string> paths = [];
    private readonly SortedDictionary<string, GameAsset> sprites = new(StringComparer.Ordinal);
    private readonly SortedDictionary<string, GameAsset> fonts = new(StringComparer.Ordinal);
    private IReadOnlyList<string> tags = [];

    public byte[] Extract()
    {
        tags = game.GetTags();
        GameAsset pool = game.GetAssetsOfClass("PoolPrefabs").Single();
        GameAsset root = Require(
            GetArray(pool.Fields, "prefabs")
                .Select(pointer => game.Dereference(pool, pointer))
                .FirstOrDefault(prefab => prefab?.Name == WindowPrefab),
            "the ScriptWindow prefab"
        );
        GameAsset window = GetComponent(root, "ScriptWindow");
        var widgetPrefabs = GetArray(window.Fields, "widgetPrefabs")
            .Select(pointer =>
            {
                GameAsset widget = Require(game.Dereference(window, pointer), "a widget prefab");
                return Require(
                    game.Dereference(widget, widget.Fields["m_GameObject"]),
                    "a widget prefab's game object"
                );
            })
            .ToList();
        if (widgetPrefabs.Count != WidgetTypes.Length)
        {
            throw new InvalidDataException(
                $"ScriptWindow has {widgetPrefabs.Count} widget prefabs, not {WidgetTypes.Length}"
            );
        }
        var setup = new JsonObject
        {
            ["canvas"] = ExtractCanvas(),
            ["quality"] = game.GetTextureQuality(),
            ["window"] = ExtractPrefab(root),
            ["widgets"] = new JsonArray(
                widgetPrefabs
                    .Select(
                        (prefab, index) =>
                            (JsonNode?)
                                new JsonObject
                                {
                                    ["type"] = WidgetTypes[index],
                                    ["prefab"] = ExtractPrefab(prefab),
                                }
                    )
                    .ToArray()
            ),
        };
        setup["theme"] = ThemeReader.Read(game);
        setup["themeTargets"] = ThemeTargetTable.Check(setup);
        setup["sprites"] = new JsonObject(
            sprites.Select(pair =>
                KeyValuePair.Create(
                    pair.Key,
                    (JsonNode?)new SpriteMetricReader(game).Measure(pair.Value)
                )
            )
        );
        AddFallbackFonts();
        setup["fonts"] = new JsonObject(
            fonts.Select(pair => KeyValuePair.Create(pair.Key, (JsonNode?)ExtractFont(pair.Value)))
        );
        return JsonSerializer
            .SerializeToUtf8Bytes(setup, Options)
            .Concat("\n"u8.ToArray())
            .ToArray();
    }

    /// <summary>
    /// Windows open under the task bar's parent (<c>ScriptWindow.Create</c>); its canvas sets the UI scale and the
    /// pixels per unit that sliced sprites' borders divide by.
    /// </summary>
    private JsonObject ExtractCanvas()
    {
        foreach (GameAsset taskBar in game.GetAssetsOfClass("uDialog_TaskBar"))
        {
            if (FindCanvas(taskBar) is { } canvas)
            {
                return canvas;
            }
        }
        throw new InvalidDataException("the task bar is on no canvas with a CanvasScaler");
    }

    private JsonObject? FindCanvas(GameAsset taskBar)
    {
        GameAsset? transform = GetTransform(
            Require(game.Dereference(taskBar, taskBar.Fields["m_GameObject"]), "the task bar")
        );
        while (transform != null)
        {
            GameAsset holder = Require(
                game.Dereference(transform, transform.Fields["m_GameObject"]),
                "a task bar parent"
            );
            GameAsset? scaler = FindComponent(holder, "CanvasScaler");
            if (scaler != null)
            {
                AssetTypeValueField fields = scaler.Fields;
                return new JsonObject
                {
                    ["scaleMode"] = fieldReader.GetEnumName(
                        scaler,
                        ["m_UiScaleMode"],
                        fields["m_UiScaleMode"].AsInt
                    ),
                    ["referencePixelsPerUnit"] = ExtractNumber(fields["m_ReferencePixelsPerUnit"]),
                    ["scaleFactor"] = ExtractNumber(fields["m_ScaleFactor"]),
                    ["referenceResolution"] = ExtractValue(
                        scaler,
                        fields["m_ReferenceResolution"],
                        []
                    ),
                    ["screenMatchMode"] = fieldReader.GetEnumName(
                        scaler,
                        ["m_ScreenMatchMode"],
                        fields["m_ScreenMatchMode"].AsInt
                    ),
                    ["matchWidthOrHeight"] = ExtractNumber(fields["m_MatchWidthOrHeight"]),
                    ["defaultSpriteDpi"] = ExtractNumber(fields["m_DefaultSpriteDPI"]),
                };
            }
            transform = game.Dereference(transform, transform.Fields["m_Father"]);
        }
        return null;
    }

    private JsonObject ExtractPrefab(GameAsset root)
    {
        RecordPaths(root, "");
        return ExtractNode(root);
    }

    private void RecordPaths(GameAsset holder, string path)
    {
        paths[(holder.File.name, holder.Info.PathId)] = path;
        foreach (GameAsset component in GetComponents(holder))
        {
            string kind = GetKind(component);
            paths[(component.File.name, component.Info.PathId)] = kind is "RectTransform"
                ? path
                : $"{path}#{kind}";
        }
        foreach (GameAsset child in GetChildren(holder))
        {
            RecordPaths(child, path.Length == 0 ? child.Name : $"{path}/{child.Name}");
        }
    }

    private JsonObject ExtractNode(GameAsset holder)
    {
        var node = new JsonObject { ["name"] = holder.Name };
        int tag = holder.Fields["m_Tag"].AsInt;
        if (tag >= GameData.FirstCustomTag)
        {
            node["tag"] = tags[tag - GameData.FirstCustomTag];
        }
        node["active"] = holder.Fields["m_IsActive"].AsBool;
        var components = new JsonObject();
        foreach (GameAsset component in GetComponents(holder))
        {
            string kind = GetKind(component);
            if (kind == "RectTransform")
            {
                node["rect"] = ExtractRect(component.Fields);
                continue;
            }
            if (!ComponentFields.TryGetValue(kind, out string[]? fields))
            {
                continue;
            }
            var values = new JsonObject();
            foreach (string name in fields)
            {
                AssetTypeValueField field = component.Fields[name];
                if (field.IsDummy)
                {
                    throw new InvalidDataException($"{kind} has no field {name}");
                }
                values[GetKey(name)] = ExtractValue(component, field, [name]);
            }
            if (!components.TryAdd(kind, values))
            {
                throw new InvalidDataException($"{holder.Name} has two {kind} components");
            }
        }
        node["components"] = components;
        var children = new JsonArray(
            GetChildren(holder).Select(child => (JsonNode?)ExtractNode(child)).ToArray()
        );
        if (children.Count > 0)
        {
            node["children"] = children;
        }
        return node;
    }

    private static JsonObject ExtractRect(AssetTypeValueField rect) =>
        new()
        {
            ["anchorMin"] = ExtractVector(rect["m_AnchorMin"]),
            ["anchorMax"] = ExtractVector(rect["m_AnchorMax"]),
            ["anchoredPosition"] = ExtractVector(rect["m_AnchoredPosition"]),
            ["sizeDelta"] = ExtractVector(rect["m_SizeDelta"]),
            ["pivot"] = ExtractVector(rect["m_Pivot"]),
            ["scale"] = ExtractVector(rect["m_LocalScale"]),
        };

    private static JsonArray ExtractVector(AssetTypeValueField vector) =>
        new(ExtractNumber(vector["x"]), ExtractNumber(vector["y"]));

    private JsonNode? ExtractValue(GameAsset owner, AssetTypeValueField field, string[] fieldPath)
    {
        if (field.TypeName.StartsWith("PPtr<", StringComparison.Ordinal))
        {
            return ExtractReference(owner, field);
        }
        if (field.Value != null)
        {
            return field.Value.ValueType switch
            {
                AssetValueType.String => field.AsString,
                AssetValueType.Bool => field.AsBool,
                _ when fieldPath is ["m_Enabled"] || fieldReader.IsBoolean(owner, fieldPath) =>
                    field.AsInt != 0,
                AssetValueType.Float or AssetValueType.Double => ExtractNumber(field),
                _ => fieldReader.GetEnumName(owner, fieldPath, field.AsLong) is { } name
                    ? name
                    : ExtractNumber(field),
            };
        }
        if (!field["m_PersistentCalls"].IsDummy)
        {
            return new JsonArray(
                field["m_PersistentCalls"]
                    ["m_Calls.Array"]
                    .Children.Select(call =>
                        (JsonNode?)
                            new JsonObject
                            {
                                ["target"] = ExtractReference(owner, call["m_Target"]),
                                ["method"] = call["m_MethodName"].AsString,
                            }
                    )
                    .ToArray()
            );
        }
        if (field.Children.Count == 1 && field.Children[0].TypeName == "Array")
        {
            return new JsonArray(
                field
                    .Children[0]
                    .Children.Select(item => ExtractValue(owner, item, [.. fieldPath, "[]"]))
                    .ToArray()
            );
        }
        var structure = new JsonObject();
        foreach (AssetTypeValueField child in field.Children)
        {
            if (!FieldExclusions.Contains(child.FieldName))
            {
                structure[GetKey(child.FieldName)] = ExtractValue(
                    owner,
                    child,
                    [.. fieldPath, child.FieldName]
                );
            }
        }
        return structure;
    }

    private JsonNode? ExtractReference(GameAsset owner, AssetTypeValueField pointer)
    {
        GameAsset? target = game.Dereference(owner, pointer);
        if (target == null)
        {
            return null;
        }
        if (paths.TryGetValue((target.File.name, target.Info.PathId), out string? path))
        {
            return path;
        }
        string name = target.Fields["m_Name"].IsDummy ? "" : target.Fields["m_Name"].AsString;
        switch ((AssetClassID)target.Info.TypeId)
        {
            case AssetClassID.Sprite:
                sprites.TryAdd(name, target);
                return name;
            case AssetClassID.Font:
                fonts.TryAdd(name, target);
                return name;
            case AssetClassID.MonoBehaviour when game.GetClass(target) == "TMP_FontAsset":
                fonts.TryAdd(name, target);
                return name;
            case AssetClassID.Material:
                return name;
            default:
                throw new InvalidDataException(
                    $"a reference from {owner.Name} leaves the prefab for {GetKind(target)} {name}"
                );
        }
    }

    /// <summary>A TextMesh Pro font asset looks a missing character up in its fallbacks first.</summary>
    private void AddFallbackFonts()
    {
        var queue = new Queue<GameAsset>(fonts.Values);
        while (queue.TryDequeue(out GameAsset? font))
        {
            if (font.Info.TypeId == (int)AssetClassID.Font)
            {
                continue;
            }
            foreach (
                AssetTypeValueField pointer in GetArray(font.Fields, "m_FallbackFontAssetTable")
            )
            {
                GameAsset fallback = Require(game.Dereference(font, pointer), "a fallback font");
                if (fonts.TryAdd(fallback.Name, fallback))
                {
                    queue.Enqueue(fallback);
                }
            }
        }
    }

    private JsonObject ExtractFont(GameAsset font)
    {
        AssetTypeValueField fields = font.Fields;
        if (font.Info.TypeId == (int)AssetClassID.Font)
        {
            return new JsonObject
            {
                ["kind"] = "Font",
                ["names"] = new JsonArray(
                    GetArray(fields, "m_FontNames")
                        .Select(name => (JsonNode?)name.AsString)
                        .ToArray()
                ),
                ["source"] =
                    FontSourceCatalog.GetFile(GetArray(fields, "m_FontNames").First().AsString)
                    ?? "",
                ["fontSize"] = ExtractNumber(fields["m_FontSize"]),
                ["lineSpacing"] = ExtractNumber(fields["m_LineSpacing"]),
                ["ascent"] = ExtractNumber(fields["m_Ascent"]),
                ["descent"] = ExtractNumber(fields["m_Descent"]),
                ["characterSpacing"] = ExtractNumber(fields["m_CharacterSpacing"]),
                ["characterPadding"] = ExtractNumber(fields["m_CharacterPadding"]),
                ["tracking"] = ExtractNumber(fields["m_Tracking"]),
                ["fontRenderingMode"] = ExtractNumber(fields["m_FontRenderingMode"]),
            };
        }
        JsonObject spec = new TextMeshFontExtractor(game, []).ExtractFontSpec(
            font,
            hasAtlases: false
        );
        spec["kind"] = "TMP_FontAsset";
        return spec;
    }

    private IEnumerable<GameAsset> GetComponents(GameAsset holder) =>
        holder
            .Fields["m_Component.Array"]
            .Children.Select(entry => game.Dereference(holder, entry["component"]))
            .OfType<GameAsset>();

    private GameAsset? FindComponent(GameAsset holder, string kind) =>
        GetComponents(holder).FirstOrDefault(component => GetKind(component) == kind);

    private GameAsset GetComponent(GameAsset holder, string kind) =>
        Require(FindComponent(holder, kind), $"{holder.Name}'s {kind}");

    private GameAsset? GetTransform(GameAsset holder) =>
        FindComponent(holder, "RectTransform") ?? FindComponent(holder, "Transform");

    private IEnumerable<GameAsset> GetChildren(GameAsset holder)
    {
        GameAsset? transform = GetTransform(holder);
        if (transform == null)
        {
            yield break;
        }
        foreach (AssetTypeValueField pointer in GetArray(transform.Fields, "m_Children"))
        {
            GameAsset child = Require(game.Dereference(transform, pointer), "a child transform");
            yield return Require(
                game.Dereference(child, child.Fields["m_GameObject"]),
                "a child's game object"
            );
        }
    }

    private string GetKind(GameAsset asset) =>
        game.GetClass(asset) ?? ((AssetClassID)asset.Info.TypeId).ToString();

    private static string GetKey(string fieldName)
    {
        string key =
            fieldName.StartsWith("m_", StringComparison.Ordinal) ? fieldName[2..]
            : fieldName.StartsWith('_') ? fieldName[1..]
            : fieldName;
        return key.Length > 1 && char.IsLower(key[1])
            ? char.ToLowerInvariant(key[0]) + key[1..]
            : key;
    }
}
