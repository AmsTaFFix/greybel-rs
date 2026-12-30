using System.Reflection;
using GreyHackMessageHook.Protocol;
using Typeport.Duplex;
using Typeport.Typedef.Core.Tags;

namespace GreyHackMessageHook.Tests.Support;

internal static class GameReader
{
    public static IEnumerable<object?> Read(NetworkMessages.RpcMessage game, MessageType type)
    {
        MethodInfo getParam = typeof(NetworkMessages.RpcMessage).GetMethod("GetParam")!;
        foreach (MessageField field in type.Fields)
        {
            Type parameterType = ResolveGameType(
                (string)Tag.Find(field.Tags, Converter.GameParamTypeTag)!.Value!
            );
            yield return getParam.MakeGenericMethod(parameterType).Invoke(game, null);
        }
    }

    private static Type ResolveGameType(string name)
    {
        Type? simple = name switch
        {
            "System.String" => typeof(string),
            "System.Int32" => typeof(int),
            "System.Int64" => typeof(long),
            "System.UInt64" => typeof(ulong),
            "System.Boolean" => typeof(bool),
            "System.Single" => typeof(float),
            "System.Double" => typeof(double),
            "System.Byte[]" => typeof(byte[]),
            "System.Int32[]" => typeof(int[]),
            _ => null,
        };
        if (simple != null)
        {
            return simple;
        }
        int argumentStart = name.IndexOf("[[", StringComparison.Ordinal);
        if (argumentStart >= 0 && name.EndsWith("]]", StringComparison.Ordinal))
        {
            Type definition = ResolveGameType(name[..argumentStart]);
            Type[] arguments = name[(argumentStart + 2)..^2]
                .Split("],[")
                .Select(ResolveGameType)
                .ToArray();
            return definition.MakeGenericType(arguments);
        }
        if (name == "UnityEngine.Vector2")
        {
            return typeof(UnityEngine.Vector2);
        }
        Type gameType =
            AppDomain
                .CurrentDomain.GetAssemblies()
                .Select(assembly => assembly.GetType(name))
                .FirstOrDefault(type => type != null)
            ?? throw new ArgumentException($"cannot find game parameter type {name}");
        return gameType;
    }
}
