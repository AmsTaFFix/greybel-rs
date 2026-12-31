#nullable enable
using Typeport.Typecast.Json.Read;
using Typeport.Typecast.Json.Values;
using Typeport.Typecast.Json.Write;

namespace GreyHackMessageHook.Payloads;

public sealed class PayloadCodec<T>
{
    private readonly IJsonCodec<T> codec;

    public PayloadCodec(IJsonCodec<T> codec)
    {
        this.codec = codec;
    }

    public string Write(T value)
    {
        var writer = new JsonWriter();

        codec.Write(writer, value);

        return writer.GetText();
    }

    public T Read(string text, T fallback) =>
        string.IsNullOrWhiteSpace(text)
            ? fallback
            : JsonReader.Parse(text).ReadDocument(codec.Read);
}
