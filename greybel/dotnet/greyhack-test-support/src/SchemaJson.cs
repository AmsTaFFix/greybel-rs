using Typeport.Typecast.Json.Errors;
using Typeport.Typecast.Json.Read;
using Typeport.Typecast.Json.Write;

namespace GreyHackTestSupport;

internal static class SchemaJson
{
    public static string Write<T>(Action<JsonWriter, T> write, T value)
    {
        var writer = new JsonWriter();
        write(writer, value);
        return writer.GetText();
    }

    public static T? Read<T>(string json, Func<JsonReader, T> read)
        where T : class
    {
        try
        {
            return JsonReader.Parse(json).ReadDocument(read);
        }
        catch (JsonDecodeException)
        {
            return null;
        }
    }
}
