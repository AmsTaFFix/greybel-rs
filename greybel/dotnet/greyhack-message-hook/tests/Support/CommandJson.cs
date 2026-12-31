using GreyHackMessageHook.TerminalExtension;
using Newtonsoft.Json;
using Newtonsoft.Json.Linq;
using JsonReader = Typeport.Typecast.Json.Read.JsonReader;
using JsonWriter = Typeport.Typecast.Json.Write.JsonWriter;

namespace GreyHackMessageHook.Tests.Support;

internal static class CommandJson
{
    public static Command Read(JToken json)
    {
        return JsonReader.Parse(json.ToString(Formatting.None)).ReadDocument(CommandCodec.Read);
    }

    public static Response ReadResponse(JToken json)
    {
        return JsonReader.Parse(json.ToString(Formatting.None)).ReadDocument(ResponseCodec.Read);
    }

    public static JToken Write(Command command)
    {
        var writer = new JsonWriter();
        CommandCodec.Write(writer, command);
        return JToken.Parse(writer.GetText());
    }

    /// <summary>
    /// Whether <paramref name="first"/> and <paramref name="second"/> are the same JSON, numbers compared by value:
    /// the JSON writers write an <c>f64</c> of 2.0 as <c>2</c>, which the fixtures write as <c>2.0</c>.
    /// </summary>
    public static bool AreEqual(JToken? first, JToken? second)
    {
        if (
            first is JValue { Type: JTokenType.Integer or JTokenType.Float } firstValue
            && second is JValue { Type: JTokenType.Integer or JTokenType.Float } secondValue
        )
        {
            return Convert.ToDouble(firstValue.Value) == Convert.ToDouble(secondValue.Value);
        }
        if (first is JContainer firstContainer && second is JContainer secondContainer)
        {
            if (first.Type != second.Type || firstContainer.Count != secondContainer.Count)
            {
                return false;
            }
            if (first is JObject firstObject && second is JObject secondObject)
            {
                return firstObject
                    .Properties()
                    .All(property => AreEqual(property.Value, secondObject[property.Name]));
            }
            return firstContainer
                .Children()
                .Zip(secondContainer.Children())
                .All(pair => AreEqual(pair.First, pair.Second));
        }
        return JToken.DeepEquals(first, second);
    }

    public static JToken WriteResponse(Response response)
    {
        var writer = new JsonWriter();
        ResponseCodec.Write(writer, response);
        return JToken.Parse(writer.GetText());
    }
}
