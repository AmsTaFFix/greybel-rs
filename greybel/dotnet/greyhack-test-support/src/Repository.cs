using System.Reflection;

namespace GreyHackTestSupport;

internal static class Repository
{
    public static readonly string Dotnet = GetFolder("GreybelDotnet");

    public static readonly string Target = GetFolder("Target");

    public static readonly string AppsManifest = GetFolder("AppsManifest");

    private static string GetFolder(string name) =>
        typeof(Repository)
            .Assembly.GetCustomAttributes<AssemblyMetadataAttribute>()
            .Single(attribute => attribute.Key == name)
            .Value!;
}
