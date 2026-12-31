using System.Collections.Generic;
using System.Text.RegularExpressions;

namespace GreyHackBrowser.GameBrowser
{
    /// <summary>Repaired versions of the game's pages whose markup PowerUI tolerates and Ultralight doesn't.</summary>
    internal static class HtmlTemplateReplacer
    {
        private const string ContentPlaceholder = "[WEB_CONTENT]";

        private class TemplateDefinition
        {
            public string Name { get; set; }

            /// <summary>Text that only this page contains.</summary>
            public string DetectionPattern { get; set; }
            public string ReplacementHtml { get; set; }

            public bool HasDynamicContent { get; set; }
        }

        private static readonly List<TemplateDefinition> Templates = new List<TemplateDefinition>
        {
            // PowerUI tolerates font: 18; and <div padding:11px;">.
            new TemplateDefinition
            {
                Name = "NetServices",
                DetectionPattern = "isp.jpg",
                HasDynamicContent = true,
                ReplacementHtml =
                    @"<!doctype html>
<html>
<head>
<style>
  h1 { font-size: 16px; text-align: center; color: grey;}
  p { color: whitesmoke; }
  body { font: 20px Helvetica, sans-serif; color: #333; margin:0; overflow-y:auto; height:100%; }
  .btn {
    background-color: #006699;
    border: 1px solid grey;
    color: white;
    padding: 8px 8px;
    text-align: center;
    text-decoration: none;
    display: inline-block;
    font-size: 18px;
    width: 130px;
  }
  article { display: block; text-align: left; width: 600px; margin: 0 auto; }  
  html{
    background-color: #10063D;
    height:100%;
  }
  .btn-sel{
      background-color: #008CD1;
  }
  .btn-group button:hover {
      background-color: #008CD1;
  }
  .btn-group{
   padding-top: 4px;
  }
  .logo{
    text-align: center;
    padding: 10px;
  }
  img{
    display: block;
    margin: 0 auto;
  }
</style>
</head>
<body>
<div style=""padding:11px;"">
<div class=""btn-group"" style=""text-align: center;"">
  <button type=""button"" class=""btn btn-primary"" id=""Home"">Main</button>
  <button type=""button"" class=""btn btn-primary"" id=""ISPConfig"">Services</button>
</div>
</div>
<article>
    <div class=""logo text-center""> 
      <p><i>[WEB_CONTENT]</i></p>
      <img src=""isp.jpg"" width=""440"" height=""180"" align=""center""><br>
    </div>
</article>
</body>
</html>",
            },
            // PowerUI tolerates font: 18; and <div padding:11px;">.
            new TemplateDefinition
            {
                Name = "CurrencyCreation",
                DetectionPattern = "Currency.jpg",
                HasDynamicContent = true,
                ReplacementHtml =
                    @"<!doctype html>
<html>
<head>
<style>
  h1 { font-size: 16px; text-align: center; color: grey;}
  p { color: whitesmoke; }
  body { font: 20px Helvetica, sans-serif; color: #333; margin:0; overflow-y:auto; height:100%; }
  .btn {
    background-color: #006100;
    border: 1px solid grey;
    color: white;
    padding: 8px 8px;
    text-align: center;
    text-decoration: none;
    display: inline-block;
    font-size: 18px;
    width: 130px;
  }
  article { display: block; text-align: left; width: 600px; margin: 0 auto; }  
  html{
    background-color: #21333D;
    height:100%;
  }
  .btn-sel{
      background-color: #008CD1;
  }
  .btn-group button:hover {
      background-color: #006199;
  }
  .btn-group{
   padding-top: 4px;
  }
  .logo{
    text-align: center;
    padding: 10px;
  }
  img{
    display: block;
    margin: 0 auto;
  }
</style>
</head>
<body>
<div style=""padding:11px;"">
<div class=""btn-group"" style=""text-align: center;"">
  <button type=""button"" class=""btn btn-primary"" id=""Home"">Main</button>
  <button type=""button"" class=""btn btn-primary"" id=""CreateCurrency"">Services</button>
</div>
</div>
<article>
    <div class=""logo text-center""> 
      <p><i>[WEB_CONTENT]</i></p>
      <img src=""Currency.jpg"" width=""440"" height=""180"" align=""center""><br>
    </div>
</article>
</body>
</html>",
            },
            // PowerUI tolerates <div padding:11px;">.
            new TemplateDefinition
            {
                Name = "HardwareManufacturer",
                DetectionPattern = "manufacturer.jpg",
                HasDynamicContent = true,
                ReplacementHtml =
                    @"<!doctype html>
<html>
<head>
<style>
  h1 { font-size: 30px; text-align: center; color: darkorchid;}
  p { color: whitesmoke; }
  body { font: 20px Helvetica, sans-serif; color: #333; margin:0; overflow-y:auto; height:100%; }
  .btn {
    background-color: #006699;
    border: 1px solid grey;
    color: white;
    padding: 8px 36px;
    text-align: center;
    text-decoration: none;
    display: inline-block;
    font-size: 12px;
  }
  article { display: block; text-align: left; width: 600px; margin: 0 auto; }  
  html{
    background-color: #0A201F;
    height:100%;
  }
  .btn-group{
    padding-top: 25px;
    text-align: center;
  }
  .logo{
    text-align: center;
    padding: 10px;
  }
  img{
    display: block;
    margin: 0 auto;
  }
</style>
</head>
<body>
<div style=""padding:11px;"">
    <div class=""btn-group"" style=""text-align: center;"">
      <button type=""button"" class=""btn btn-primary"" id=""Home"">Main</button>
      <button type=""button"" class=""btn btn-primary"" id=""FindDeviceManual"">Device Manuals</button>
    </div>
</div>
<article>
    <div class=""logo text-center""> 
      <p><i>[WEB_CONTENT]</i></p>
      <img src=""manufacturer.jpg"" width=""540"" height=""195"" align=""center"">
    </div>    
</article>
</body>
</html>",
            },
            // PowerUI tolerates mismatched <h1></p> tags.
            new TemplateDefinition
            {
                Name = "HotelMission",
                DetectionPattern = "hotel.jpg",
                HasDynamicContent = false,
                ReplacementHtml =
                    @"<!doctype html>
<html>
<head>
<style>
  h1 { font-size: 30px; text-align: center; color: darkorchid;}
  p { color: whitesmoke; }
  body { font: 20px Helvetica, sans-serif; color: #333; margin:0; overflow-y:auto; height:100%; }
  .btn {
    background-color: #006699;
    border: 1px solid grey;
    color: white;
    padding: 8px 36px;
    text-align: center;
    text-decoration: none;
    display: inline-block;
    font-size: 16px;
  }
  article { display: block; text-align: left; width: 600px; margin: 0 auto; }  
  html{
    background-color: black;
    height:100%;
  }
  .btn-group{
    padding-top: 25px;
    text-align: center;
  }
  .logo{
    text-align: center;
    padding: 10px;
  }
  img{
    display: block;
    margin: 0 auto;
  }
</style>
</head>
<body>
<article>
    <div class=""logo text-center"">
      <h1 style=""font-family: monospace;"">Hotel Darkroad</h1>
    </div>    
    <img src=""hotel.jpg"" align=""middle"">    

    <div class=""logo text-center""> 
        <h1 style=""font-family: monospace; font-size: 20px;"">If you are looking for Privacy this is your place</h1>
        <h1 style=""font-family: impact; color: darkorange;"">[Book closed temporarily]</h1>
    </div>    
</article>
</body>
</html>",
            },
        };

        public static string Process(string html)
        {
            if (string.IsNullOrEmpty(html))
                return html;

            foreach (var template in Templates)
            {
                if (!html.Contains(template.DetectionPattern))
                    continue;

                return template.HasDynamicContent
                    ? template.ReplacementHtml.Replace(
                        ContentPlaceholder,
                        ExtractDynamicContent(html)
                    )
                    : template.ReplacementHtml;
            }

            return html;
        }

        private static string ExtractDynamicContent(string html)
        {
            var match = Regex.Match(
                html,
                @"<p>\s*<i>(.+?)</i>\s*</p>",
                RegexOptions.Singleline | RegexOptions.IgnoreCase
            );

            if (match.Success)
                return LegacyHtmlConverter.Convert(match.Groups[1].Value.Trim());

            match = Regex.Match(
                html,
                @"<p>(.+?)</p>",
                RegexOptions.Singleline | RegexOptions.IgnoreCase
            );

            if (match.Success)
            {
                string content = match.Groups[1].Value.Trim();

                if (
                    content.Length > 0
                    && !content.Contains("Sorry for the inconvenience")
                    && !content.Contains("The Team")
                )
                    return LegacyHtmlConverter.Convert(content);
            }

            return ContentPlaceholder;
        }
    }
}
