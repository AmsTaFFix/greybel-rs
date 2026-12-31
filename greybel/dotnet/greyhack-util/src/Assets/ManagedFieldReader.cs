using Mono.Cecil;

namespace GreyHackUtil.Assets;

/// <summary>
/// Unity type trees represent enum and Boolean fields as integers. A <c>fieldPath</c> names the serialized fields
/// from the component down; <c>[]</c> steps into an array's items.
/// </summary>
internal sealed class ManagedFieldReader(GameData game, string managedFolder) : IDisposable
{
    private readonly DefaultAssemblyResolver resolver = CreateResolver(managedFolder);
    private readonly Dictionary<string, ModuleDefinition?> modules = [];
    private readonly Dictionary<(long Script, string Path), TypeDefinition?> fieldTypes = [];

    public string? GetEnumName(GameAsset component, IReadOnlyList<string> fieldPath, long value) =>
        FindFieldType(component, fieldPath) is { IsEnum: true } type
            ? GetMemberName(type, value)
            : null;

    public bool IsBoolean(GameAsset component, IReadOnlyList<string> fieldPath) =>
        FindFieldType(component, fieldPath)?.FullName == "System.Boolean";

    private TypeDefinition? FindFieldType(GameAsset component, IReadOnlyList<string> fieldPath)
    {
        GameAsset? script = component.Fields["m_Script"].IsDummy
            ? null
            : game.Dereference(component, component.Fields["m_Script"]);
        if (script == null)
        {
            return null;
        }
        var key = (script.Info.PathId, string.Join('.', fieldPath));
        if (!fieldTypes.TryGetValue(key, out TypeDefinition? type))
        {
            fieldTypes[key] = type = ReadFieldType(script, fieldPath);
        }
        return type;
    }

    private TypeDefinition? ReadFieldType(GameAsset script, IReadOnlyList<string> fieldPath)
    {
        string assembly = script.Fields["m_AssemblyName"].AsString;
        if (!assembly.EndsWith(".dll", StringComparison.Ordinal))
        {
            assembly += ".dll";
        }
        string scriptNamespace = script.Fields["m_Namespace"].AsString;
        string name = script.Fields["m_ClassName"].AsString;
        TypeReference? type = GetModule(assembly)
            ?.GetType(scriptNamespace.Length == 0 ? name : $"{scriptNamespace}.{name}");
        foreach (string segment in fieldPath)
        {
            if (type == null)
            {
                return null;
            }
            type = segment == "[]" ? GetItemType(type) : FindDeclaredType(type.Resolve(), segment);
        }
        return type?.Resolve();
    }

    private static TypeReference? GetItemType(TypeReference type) =>
        type switch
        {
            ArrayType array => array.ElementType,
            GenericInstanceType generic => generic.GenericArguments[0],
            _ => null,
        };

    private static TypeReference? FindDeclaredType(TypeDefinition? type, string fieldName)
    {
        while (type != null)
        {
            FieldDefinition? field = type.Fields.FirstOrDefault(candidate =>
                candidate.Name == fieldName
            );
            if (field != null)
            {
                return field.FieldType;
            }
            type = type.BaseType?.Resolve();
        }
        return null;
    }

    private static string? GetMemberName(TypeDefinition type, long value)
    {
        var members = type
            .Fields.Where(field => field.IsStatic && field.IsLiteral)
            .Select(field => (field.Name, Value: Convert.ToInt64(field.Constant)))
            .ToList();
        foreach (var member in members)
        {
            if (member.Value == value)
            {
                return member.Name;
            }
        }
        var parts = members
            .Where(member => member.Value != 0 && (value & member.Value) == member.Value)
            .ToList();
        long union = parts.Aggregate(0L, (all, member) => all | member.Value);
        return parts.Count > 0 && union == value
            ? string.Join('|', parts.Select(member => member.Name))
            : null;
    }

    private ModuleDefinition? GetModule(string assembly)
    {
        if (!modules.TryGetValue(assembly, out ModuleDefinition? module))
        {
            string path = Path.Combine(managedFolder, assembly);
            module = File.Exists(path)
                ? ModuleDefinition.ReadModule(
                    path,
                    new ReaderParameters { AssemblyResolver = resolver }
                )
                : null;
            modules[assembly] = module;
        }
        return module;
    }

    private static DefaultAssemblyResolver CreateResolver(string folder)
    {
        var resolver = new DefaultAssemblyResolver();
        resolver.AddSearchDirectory(folder);
        return resolver;
    }

    public void Dispose()
    {
        foreach (ModuleDefinition module in modules.Values.OfType<ModuleDefinition>())
        {
            module.Dispose();
        }
        resolver.Dispose();
    }
}
