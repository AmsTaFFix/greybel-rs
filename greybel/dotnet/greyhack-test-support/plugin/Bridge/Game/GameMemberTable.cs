using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;

namespace GreyHackTestSupport.Plugin.Bridge.Game;

internal static class GameMemberTable
{
    public static IReadOnlyList<string> GetMissingMembers() =>
        new[] { typeof(GameField), typeof(GameMethod) }
            .SelectMany(table =>
                table
                    .GetFields(BindingFlags.Public | BindingFlags.Static)
                    .Where(field => field.GetValue(null) == null)
                    .Select(field => $"{table.Name}.{field.Name}")
            )
            .ToList();

    /// <summary>A missing game member would otherwise read as a default value.</summary>
    public static void CheckMembers()
    {
        IReadOnlyList<string> absent = GetMissingMembers();
        if (absent.Count > 0)
        {
            throw new InvalidOperationException(
                $"The game has none of these members the test support reads: {string.Join(", ", absent)}. Update GameField or GameMethod."
            );
        }
    }
}
