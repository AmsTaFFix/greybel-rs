using System;
using HtmlAgilityPack;

namespace GreyHackBrowser.GameBrowser
{
    internal static class HtmlImagePreprocessor
    {
        private static readonly string[] ImageExtensions =
        {
            ".png",
            ".jpg",
            ".jpeg",
            ".gif",
            ".webp",
        };
        private static readonly string[] ImageAttributes = { "src", "background" };

        public static string Process(string html)
        {
            if (string.IsNullOrEmpty(html))
                return html;

            try
            {
                var document = new HtmlDocument { OptionWriteEmptyNodes = true };

                document.LoadHtml(html);

                bool hasChanges = false;

                foreach (var attribute in ImageAttributes)
                {
                    var nodes = document.DocumentNode.SelectNodes($"//*[@{attribute}]");

                    if (nodes == null)
                        continue;

                    foreach (var node in nodes)
                    {
                        string source = node.GetAttributeValue(attribute, null);
                        string imageSource = ToImageSource(source);

                        if (imageSource != source)
                        {
                            node.SetAttributeValue(attribute, imageSource);
                            hasChanges = true;
                        }
                    }
                }

                return hasChanges ? document.DocumentNode.OuterHtml : html;
            }
            catch (Exception exception)
            {
                Plugin.Log.LogWarning($"Image references were not converted: {exception.Message}");
                return html;
            }
        }

        private static string ToImageSource(string source)
        {
            if (string.IsNullOrEmpty(source))
                return source;

            foreach (var extension in ImageExtensions)
            {
                if (source.EndsWith(extension, StringComparison.OrdinalIgnoreCase))
                    return source.Substring(0, source.Length - extension.Length) + ".imgsrc";
            }

            return source;
        }
    }
}
