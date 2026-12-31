using GreyHackTestSupport.Setup;

namespace GreyHackTestSupport.Game;

internal sealed record GameOptions(
    WorkFolder WorkFolder,
    BepInExMajor Major,
    int Port,
    int TestPort,
    TimeSpan Timeout,
    GameDisplay Display,
    /// <summary>
    /// Names as greyhack-setup's <c>--features</c> takes them; an empty list enables none, and null retains the
    /// message hook's setting.
    /// </summary>
    IReadOnlyList<string>? Features
);
