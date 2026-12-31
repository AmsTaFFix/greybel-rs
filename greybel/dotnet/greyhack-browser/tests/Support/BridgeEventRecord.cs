using GreyHackBrowser.Native;

namespace GreyHackBrowser.Tests.Support;

internal sealed record BridgeEventRecord(
    BrowserEventKind Kind,
    uint View,
    BrowserLoadStage Stage,
    string Name,
    string Argument,
    string Message,
    string Text,
    bool IsTrusted
);
