using System.Text.Json.Nodes;
using AssetsTools.NET;
using AssetsTools.NET.Extra;

namespace GreyHackUtil.Assets;

internal sealed record GameAsset(
    AssetsFileInstance File,
    AssetFileInfo Info,
    AssetTypeValueField Fields
)
{
    public string Name => Fields["m_Name"].AsString;
}

internal sealed class GameData
{
    private static readonly string[] SerializedFiles =
    [
        "globalgamemanagers",
        "globalgamemanagers.assets",
        "resources.assets",
        "sharedassets0.assets",
        "sharedassets1.assets",
        "level0",
        "level1",
    ];

    private readonly AssetsManager manager = new();
    private readonly List<AssetsFileInstance> files = [];
    private readonly Dictionary<(string File, long PathId), string> classes = [];

    public IReadOnlyList<(string Path, GameAsset? Asset)> Resources { get; }

    public string ManagedFolder { get; }

    public GameData(string folder, string cache)
    {
        ManagedFolder = Path.Combine(folder, "Managed");
        manager.MonoTempGenerator = new MonoCecilTempGenerator(ManagedFolder);
        foreach (string name in SerializedFiles)
        {
            string path = Path.Combine(folder, name);
            if (File.Exists(path))
            {
                files.Add(manager.LoadAssetsFile(path, loadDeps: false));
            }
        }
        string version = files[0].file.Metadata.UnityVersion;
        manager.LoadClassPackage(ClassPackage.Build(cache, version));
        manager.LoadClassDatabaseFromPackage(version);
        foreach (AssetsFileInstance file in files)
        {
            foreach (AssetFileInfo info in file.file.GetAssetsOfType(AssetClassID.MonoBehaviour))
            {
                AssetTypeValueField fields = manager.GetBaseField(
                    file,
                    info,
                    AssetReadFlags.SkipMonoBehaviourFields
                );
                GameAsset? script = Dereference(file, fields["m_Script"]);
                if (script != null)
                {
                    classes[(file.name, info.PathId)] = script.Fields["m_ClassName"].AsString;
                }
            }
        }
        AssetsFileInstance globals = files.Single(file => file.name == "globalgamemanagers");
        AssetFileInfo resourceManager = globals
            .file.GetAssetsOfType(AssetClassID.ResourceManager)
            .Single();
        Resources = manager
            .GetBaseField(globals, resourceManager)["m_Container.Array"]
            .Children.Select(pair => (pair["first"].AsString, Dereference(globals, pair["second"])))
            .ToList();
    }

    public GameAsset? Dereference(AssetsFileInstance file, AssetTypeValueField pointer)
    {
        if (pointer["m_PathID"].AsLong == 0)
        {
            return null;
        }
        AssetExternal external = manager.GetExtAsset(file, pointer);
        return external.info == null
            ? null
            : new GameAsset(external.file, external.info, external.baseField);
    }

    public GameAsset? Dereference(GameAsset source, AssetTypeValueField pointer) =>
        Dereference(source.File, pointer);

    public string? GetClass(GameAsset asset) =>
        classes.GetValueOrDefault((asset.File.name, asset.Info.PathId));

    public IEnumerable<GameAsset> GetAssetsOfClass(string name)
    {
        foreach (var ((fileName, pathId), className) in classes)
        {
            if (className != name)
            {
                continue;
            }
            AssetsFileInstance file = files.Single(candidate => candidate.name == fileName);
            AssetFileInfo info = file.file.GetAssetInfo(pathId);
            yield return new GameAsset(file, info, manager.GetBaseField(file, info));
        }
    }

    /// <summary><c>GameObject.m_Tag</c> numbers custom tags from <see cref="FirstCustomTag"/>.</summary>
    public IReadOnlyList<string> GetTags()
    {
        AssetsFileInstance globals = files.Single(file => file.name == "globalgamemanagers");
        AssetFileInfo tagManager = globals.file.GetAssetsOfType(AssetClassID.TagManager).Single();
        return manager
            .GetBaseField(globals, tagManager)["tags.Array"]
            .Children.Select(tag => tag.AsString)
            .ToList();
    }

    /// <summary><c>anisotropicTextures</c>: 0 off, 1 per texture, 2 forced on.</summary>
    public JsonObject GetTextureQuality()
    {
        AssetsFileInstance globals = files.Single(file => file.name == "globalgamemanagers");
        AssetFileInfo quality = globals.file.GetAssetsOfType(AssetClassID.QualitySettings).Single();
        AssetTypeValueField fields = manager.GetBaseField(globals, quality);
        return new JsonObject
        {
            ["currentQuality"] = fields["m_CurrentQuality"].AsInt,
            ["levels"] = new JsonArray(
                fields["m_QualitySettings.Array"]
                    .Children.Select(level =>
                        (JsonNode?)
                            new JsonObject
                            {
                                ["name"] = level["name"].AsString,
                                ["anisotropicTextures"] = level["anisotropicTextures"].AsInt,
                                ["textureLimit"] = level.Get("globalTextureMipmapLimit").IsDummy
                                    ? level["masterTextureLimit"].AsInt
                                    : level["globalTextureMipmapLimit"].AsInt,
                            }
                    )
                    .ToArray()
            ),
        };
    }

    public const int FirstCustomTag = 20000;

    public IEnumerable<GameAsset> GetResources(string path) =>
        Resources
            .Where(resource => resource.Path == path && resource.Asset != null)
            .Select(resource => resource.Asset!);

    public (int Width, int Height, byte[] Bgra) ReadPixels(GameAsset texture)
    {
        var file = AssetsTools.NET.Texture.TextureFile.ReadTextureFile(texture.Fields);
        file.FillPictureData(texture.File);
        byte[] bottomUp = file.DecodeTextureRaw(file.pictureData);
        int width = file.m_Width;
        int height = file.m_Height;
        int stride = width * 4;
        byte[] topDown = new byte[bottomUp.Length];
        for (int row = 0; row < height; row++)
        {
            Buffer.BlockCopy(bottomUp, row * stride, topDown, (height - 1 - row) * stride, stride);
        }
        return (width, height, topDown);
    }

    /// <summary>Rows start at the top of the sprite's fractional texture rectangle.</summary>
    public (int Width, int Height, byte[] Bgra) ReadSpritePixels(GameAsset sprite)
    {
        var (texture, rect) = FindSpriteTexture(sprite);
        var (width, height, bgra) = ReadPixels(texture);
        float x = rect["x"].AsFloat;
        float y = rect["y"].AsFloat;
        int left = (int)MathF.Floor(x);
        int bottom = (int)MathF.Floor(y);
        int spriteWidth = (int)MathF.Ceiling(x + rect["width"].AsFloat) - left;
        int spriteHeight = (int)MathF.Ceiling(y + rect["height"].AsFloat) - bottom;
        byte[] pixels = new byte[spriteWidth * spriteHeight * 4];
        for (int row = 0; row < spriteHeight; row++)
        {
            int sourceRow = height - bottom - spriteHeight + row;
            Buffer.BlockCopy(
                bgra,
                (sourceRow * width + left) * 4,
                pixels,
                row * spriteWidth * 4,
                spriteWidth * 4
            );
        }
        return (spriteWidth, spriteHeight, pixels);
    }

    public AssetTypeValueField FindSpriteTextureRect(GameAsset sprite) =>
        FindSpriteTexture(sprite).Rect;

    /// <summary><c>FilterMode</c>: 0 point, 1 bilinear, 2 trilinear.</summary>
    public JsonObject DescribeSpriteTexture(GameAsset sprite)
    {
        var (texture, _) = FindSpriteTexture(sprite);
        AssetTypeValueField settings = texture.Fields["m_TextureSettings"];
        return new JsonObject
        {
            ["width"] = texture.Fields["m_Width"].AsInt,
            ["height"] = texture.Fields["m_Height"].AsInt,
            ["mipCount"] = texture.Fields["m_MipCount"].AsInt,
            ["filterMode"] = settings["m_FilterMode"].AsInt,
            ["mipBias"] = AssetFieldReader.ExtractNumber(settings["m_MipBias"]),
            ["anisotropy"] = settings["m_Aniso"].AsInt,
        };
    }

    /// <summary>A sprite packed into an atlas stores its texture and rectangle under its render data key.</summary>
    private (GameAsset Texture, AssetTypeValueField Rect) FindSpriteTexture(GameAsset sprite)
    {
        AssetTypeValueField renderData = sprite.Fields["m_RD"];
        GameAsset? texture = Dereference(sprite, renderData["texture"]);
        AssetTypeValueField rect = renderData["textureRect"];
        if (texture == null)
        {
            GameAsset atlas =
                Dereference(sprite, sprite.Fields["m_SpriteAtlas"])
                ?? throw new InvalidDataException($"the sprite {sprite.Name} has no texture");
            AssetTypeValueField key = sprite.Fields["m_RenderDataKey"];
            AssetTypeValueField entry = atlas
                .Fields["m_RenderDataMap.Array"]
                .Children.First(pair => IsSameRenderDataKey(pair["first"], key))["second"];
            texture =
                Dereference(atlas, entry["texture"])
                ?? throw new InvalidDataException($"the atlas of {sprite.Name} has no texture");
            rect = entry["textureRect"];
        }
        return (texture, rect);
    }

    private static bool IsSameRenderDataKey(
        AssetTypeValueField first,
        AssetTypeValueField second
    ) =>
        first["second"].AsLong == second["second"].AsLong
        && Enumerable
            .Range(0, 4)
            .All(index =>
                first["first"][$"data[{index}]"].AsUInt == second["first"][$"data[{index}]"].AsUInt
            );
}
