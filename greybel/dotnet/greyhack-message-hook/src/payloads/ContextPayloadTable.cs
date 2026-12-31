#nullable enable
using System.Collections.Generic;
using Typeport.Typecast.Json.Values;

namespace GreyHackMessageHook.Payloads;

public static class ContextPayloadTable
{
    public static readonly PayloadCodec<IReadOnlyList<string>> Parameters = new(
        JsonValue.CreateList(JsonValue.String)
    );

    public static readonly PayloadCodec<IReadOnlyList<Breakpoint>> Breakpoints = new(
        JsonValue.CreateList(new JsonCodec<Breakpoint>(BreakpointCodec.Write, BreakpointCodec.Read))
    );

    public static readonly PayloadCodec<LineMap> SourceMap = new(
        new JsonCodec<LineMap>(LineMapCodec.Write, LineMapCodec.Read)
    );

    /// <summary>Each variable's code form, keyed by name.</summary>
    public static readonly PayloadCodec<IReadOnlyDictionary<string, string>> States = new(
        JsonValue.CreateRecord(JsonValue.StringKey, JsonValue.String)
    );

    public static readonly PayloadCodec<IReadOnlyList<StackItem>> StackTrace = new(
        JsonValue.CreateList(new JsonCodec<StackItem>(StackItemCodec.Write, StackItemCodec.Read))
    );

    public static readonly PayloadCodec<IReadOnlyList<DebugFrame>> Frames = new(
        JsonValue.CreateList(new JsonCodec<DebugFrame>(DebugFrameCodec.Write, DebugFrameCodec.Read))
    );

    public static readonly PayloadCodec<IReadOnlyList<DebugEntry>> Entries = new(
        JsonValue.CreateList(new JsonCodec<DebugEntry>(DebugEntryCodec.Write, DebugEntryCodec.Read))
    );

    public static readonly PayloadCodec<DebugValue> Value = new(
        new JsonCodec<DebugValue>(DebugValueCodec.Write, DebugValueCodec.Read)
    );

    public static readonly PayloadCodec<IReadOnlyList<LineProfileEntry>> LineProfileEntries = new(
        JsonValue.CreateList(
            new JsonCodec<LineProfileEntry>(LineProfileEntryCodec.Write, LineProfileEntryCodec.Read)
        )
    );

    public static readonly PayloadCodec<IReadOnlyList<ProfileEntry>> ProfileEntries = new(
        JsonValue.CreateList(
            new JsonCodec<ProfileEntry>(ProfileEntryCodec.Write, ProfileEntryCodec.Read)
        )
    );
}
