using System;
using System.Collections.Generic;
using System.Linq;
using System.Text.RegularExpressions;
using HtmlAgilityPack;

namespace GreyHackBrowser.GameBrowser
{
    /// <summary>Rewrites the HTML 4 markup the game's pages use, which PowerUI renders and Ultralight doesn't.</summary>
    internal static class LegacyHtmlConverter
    {
        /// <summary>Pixel sizes of HTML 4's <c>&lt;font size&gt;</c> 1 to 7.</summary>
        private static readonly int[] FontSizes = { 10, 13, 16, 18, 24, 32, 48 };

        private static readonly Regex CssAttribute = new Regex(
            @"<(\w+)\s+([\w-]+:\s*[^""'>\s]+;?)\s*("">|""\s|>)",
            RegexOptions.IgnoreCase
        );

        private static readonly Regex StrayEndTag = new Regex(
            @"^\s*</div>\s*",
            RegexOptions.IgnoreCase
        );

        public static string Convert(string html)
        {
            if (string.IsNullOrEmpty(html))
                return html;

            try
            {
                var document = new HtmlDocument { OptionWriteEmptyNodes = true };

                document.LoadHtml(html);

                bool hasChanges = ConvertFontTags(document) | ConvertCenterTags(document);

                return hasChanges ? document.DocumentNode.OuterHtml : html;
            }
            catch (Exception exception)
            {
                Plugin.Log.LogWarning($"Legacy HTML was not converted: {exception.Message}");
                return html;
            }
        }

        /// <summary>
        /// Repairs markup the HTML parser can't: CSS written as an attribute (<c>&lt;div padding:11px;"&gt;</c>) and a
        /// closing <c>&lt;/div&gt;</c> before any content.
        /// </summary>
        public static string RepairMarkup(string html)
        {
            if (string.IsNullOrEmpty(html))
                return html;

            string result = CssAttribute.Replace(
                html,
                match =>
                {
                    string css = match.Groups[2].Value;

                    if (!css.Contains(":") || css.Contains("="))
                        return match.Value;

                    return $"<{match.Groups[1].Value} style=\"{css}\"{match.Groups[3].Value.TrimStart('"')}";
                }
            );

            return StrayEndTag.Replace(result, "");
        }

        private static bool ConvertFontTags(HtmlDocument document)
        {
            var fonts = document.DocumentNode.SelectNodes("//font");

            if (fonts == null || fonts.Count == 0)
                return false;

            foreach (var font in fonts.ToList())
            {
                var styles = new List<string>();
                string size = font.GetAttributeValue("size", null);
                string color = font.GetAttributeValue("color", null);
                string face = font.GetAttributeValue("face", null);

                if (!string.IsNullOrEmpty(size))
                {
                    // PowerUI reads sizes above 7 as pixels.
                    if (int.TryParse(size, out int sizeValue))
                        styles.Add(
                            $"font-size:{(sizeValue >= 1 && sizeValue <= 7 ? FontSizes[sizeValue - 1] : sizeValue)}px"
                        );
                    else
                        styles.Add($"font-size:{size}");
                }

                if (!string.IsNullOrEmpty(color))
                    styles.Add($"color:{color}");

                if (!string.IsNullOrEmpty(face))
                    styles.Add($"font-family:{face}");

                var span = document.CreateElement("span");

                if (styles.Count > 0)
                    span.SetAttributeValue("style", string.Join("; ", styles));

                foreach (var attribute in font.Attributes)
                {
                    if (
                        attribute.Name != "size"
                        && attribute.Name != "color"
                        && attribute.Name != "face"
                    )
                        span.SetAttributeValue(attribute.Name, attribute.Value);
                }

                Replace(font, span);
            }

            return true;
        }

        private static bool ConvertCenterTags(HtmlDocument document)
        {
            var centers = document.DocumentNode.SelectNodes("//center");

            if (centers == null || centers.Count == 0)
                return false;

            foreach (var center in centers.ToList())
            {
                var div = document.CreateElement("div");
                string style = center.GetAttributeValue("style", "");

                div.SetAttributeValue(
                    "style",
                    string.IsNullOrEmpty(style)
                        ? "text-align:center"
                        : $"text-align:center; {style}"
                );

                foreach (var attribute in center.Attributes)
                {
                    if (attribute.Name != "style")
                        div.SetAttributeValue(attribute.Name, attribute.Value);
                }

                Replace(center, div);
            }

            return true;
        }

        private static void Replace(HtmlNode node, HtmlNode replacement)
        {
            foreach (var child in node.ChildNodes.ToList())
                replacement.AppendChild(child);

            node.ParentNode.ReplaceChild(replacement, node);
        }
    }
}
