using System;
using System.Globalization;
using HtmlAgilityPack;

namespace GreyHackBrowser.GameBrowser
{
    /// <summary>Adds a style sheet before the page's own styles, so the page can override it.</summary>
    internal static class HtmlStyleInjector
    {
        public static string Inject(string html, string css, float zoom = 1.0f)
        {
            if (string.IsNullOrEmpty(html))
                return html;

            // Scales the page like PowerUI's device pixel ratio.
            string zoomCss =
                Math.Abs(zoom - 1.0f) < 0.001f
                    ? ""
                    : $"html {{ zoom: {zoom.ToString(CultureInfo.InvariantCulture)}; }}";
            string fullCss = (css ?? "") + zoomCss;

            if (fullCss.Length == 0)
                return html;

            try
            {
                var document = new HtmlDocument { OptionWriteEmptyNodes = true };

                document.LoadHtml(html);

                var style = document.CreateElement("style");

                style.SetAttributeValue("type", "text/css");
                style.InnerHtml = fullCss;

                var head = document.DocumentNode.SelectSingleNode("//head");
                var root = document.DocumentNode.SelectSingleNode("//html");

                if (head != null)
                {
                    head.PrependChild(style);
                }
                else if (root != null)
                {
                    var newHead = document.CreateElement("head");

                    newHead.AppendChild(style);
                    root.PrependChild(newHead);
                }
                else
                {
                    document.DocumentNode.PrependChild(style);
                }

                return document.DocumentNode.OuterHtml;
            }
            catch (Exception exception)
            {
                Plugin.Log.LogWarning(
                    $"The style sheet was prepended as text: {exception.Message}"
                );
                return $"<style type=\"text/css\">{fullCss}</style>{html}";
            }
        }
    }
}
