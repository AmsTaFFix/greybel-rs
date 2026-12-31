namespace GreyHackBrowser.Tests.Support;

internal static class TestPages
{
    public const string ReportBootstrap =
        "(function (send) { window.report = function (name, value) { send(name, String(value)); }; })";

    public const string Buttons =
        "<style>html, body { margin: 0; } div { height: 20px; }</style>"
        + "<div class='btn btn-primary' id='Main'>main</div>"
        + "<div class='btn btn-primary' id='HackShopTools'>shop</div>";

    public const string ButtonMarkup =
        "<div class=\"btn btn-primary\" id=\"Main\">main</div>"
        + "<a CLASS='btn-primary  btn' ID=Jobs>jobs</a>"
        + "<div class=\"btn\" id=\"Plain\"></div>"
        + "<div class=\"btn btn-primary\">no id</div>"
        + "<div id=\"Late\" class=\"btn btn-primary\" class=\"other\"></div>"
        + "<div class=\"other\" class=\"btn btn-primary\" id=\"Second\"></div>";
}
