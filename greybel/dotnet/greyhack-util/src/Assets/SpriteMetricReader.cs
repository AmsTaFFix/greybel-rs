using System.Text.Json.Nodes;
using AssetsTools.NET;
using static GreyHackUtil.Assets.AssetFieldReader;

namespace GreyHackUtil.Assets;

/// <summary>
/// <c>size</c> is the texel bounds of the sprite's fractional texture rectangle. <c>textureOffset</c> is measured
/// from the sprite's bottom left and becomes padding when <c>Image</c> draws a simple sprite. Colours are 0–255 RGBA;
/// rows and columns start at the top left.
/// </summary>
internal sealed class SpriteMetricReader(GameData game)
{
    private const int OpaqueAlpha = 128;

    public JsonObject Measure(GameAsset sprite)
    {
        var (width, height, bgra) = game.ReadSpritePixels(sprite);
        AssetTypeValueField textureRect = game.FindSpriteTextureRect(sprite);
        AssetTypeValueField border = sprite.Fields["m_Border"];
        int left = (int)border["x"].AsFloat;
        int bottom = (int)border["y"].AsFloat;
        int right = (int)border["z"].AsFloat;
        int top = (int)border["w"].AsFloat;
        int[] GetPixel(int x, int y)
        {
            int offset = (y * width + x) * 4;
            return [bgra[offset + 2], bgra[offset + 1], bgra[offset], bgra[offset + 3]];
        }
        JsonArray ToColor(int[] pixel) =>
            new(pixel.Select(channel => (JsonNode?)channel).ToArray());
        AssetTypeValueField spriteRect = sprite.Fields["m_Rect"];
        AssetTypeValueField offset = sprite.Fields["m_RD"]["textureRectOffset"];
        var metrics = new JsonObject
        {
            ["size"] = new JsonArray(width, height),
            ["rect"] = new JsonArray(
                ExtractNumber(spriteRect["width"]),
                ExtractNumber(spriteRect["height"])
            ),
            ["textureSize"] = new JsonArray(
                ExtractNumber(textureRect["width"]),
                ExtractNumber(textureRect["height"])
            ),
            ["texture"] = game.DescribeSpriteTexture(sprite),
            ["texturePosition"] = new JsonArray(
                ExtractNumber(textureRect["x"]),
                ExtractNumber(textureRect["y"])
            ),
            ["textureOffset"] = new JsonArray(
                ExtractNumber(offset["x"]),
                ExtractNumber(offset["y"])
            ),
            ["border"] = new JsonArray(left, bottom, right, top),
            ["pixelsPerUnit"] = ExtractNumber(sprite.Fields["m_PixelsToUnits"]),
            ["opaqueRect"] = MeasureOpaqueRect(width, height, GetPixel),
        };
        if (left + bottom + right + top == 0)
        {
            var opaque = Enumerable
                .Range(0, height)
                .SelectMany(y => Enumerable.Range(0, width).Select(x => GetPixel(x, y)))
                .Where(pixel => pixel[3] >= OpaqueAlpha)
                .ToList();
            metrics["color"] =
                opaque.Count == 0
                    ? null
                    : ToColor([
                        .. Enumerable
                            .Range(0, 3)
                            .Select(channel =>
                                (int)Math.Round(opaque.Average(pixel => pixel[channel]))
                            ),
                        opaque.Max(pixel => pixel[3]),
                    ]);
            return metrics;
        }
        int centerX = width / 2;
        int centerY = height / 2;
        JsonArray GetRun(int count, Func<int, int[]> pixel) =>
            new(
                Enumerable
                    .Range(0, count)
                    .Select(index => (JsonNode?)ToColor(pixel(index)))
                    .ToArray()
            );
        metrics["edgeTop"] = GetRun(top, row => GetPixel(centerX, row));
        metrics["edgeBottom"] = GetRun(bottom, row => GetPixel(centerX, height - 1 - row));
        metrics["edgeLeft"] = GetRun(left, column => GetPixel(column, centerY));
        metrics["edgeRight"] = GetRun(right, column => GetPixel(width - 1 - column, centerY));
        metrics["center"] = ToColor(GetPixel(centerX, centerY));
        metrics["centerTop"] = ToColor(GetPixel(centerX, Math.Min(top, height - 1)));
        metrics["centerBottom"] = ToColor(GetPixel(centerX, Math.Max(height - 1 - bottom, 0)));
        metrics["cornerInsets"] = new JsonArray(
            Enumerable
                .Range(0, top)
                .Select(row =>
                    (JsonNode?)
                        Enumerable
                            .Range(0, left)
                            .TakeWhile(column => GetPixel(column, row)[3] < OpaqueAlpha)
                            .Count()
                )
                .ToArray()
        );
        return metrics;
    }

    private static JsonNode? MeasureOpaqueRect(int width, int height, Func<int, int, int[]> pixel)
    {
        int minX = width;
        int minY = height;
        int maxX = -1;
        int maxY = -1;
        for (int y = 0; y < height; y++)
        {
            for (int x = 0; x < width; x++)
            {
                if (pixel(x, y)[3] >= OpaqueAlpha)
                {
                    minX = Math.Min(minX, x);
                    minY = Math.Min(minY, y);
                    maxX = Math.Max(maxX, x);
                    maxY = Math.Max(maxY, y);
                }
            }
        }
        return maxX < 0 ? null : new JsonArray(minX, minY, maxX - minX + 1, maxY - minY + 1);
    }
}
