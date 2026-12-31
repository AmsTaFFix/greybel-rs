using System.Collections.Generic;
using System.IO;
using GreyHackTestSupport.Plugin.Bridge.Game;
using Newtonsoft.Json;

namespace GreyHackTestSupport.Plugin.Bridge.Setup;

/// <summary>
/// Restoration data is stored beside the plugin to survive game exit, since the game persists the changes.
/// </summary>
internal sealed class WorldRestore(Player player, RouterKernel kernels)
{
    private readonly Dictionary<string, string> replacedKernels = ReadJson<
        Dictionary<string, string>
    >(ReplacedKernelsPath);

    private readonly Dictionary<string, List<HwFirewallRule.Action>> allowedFirewalls = ReadJson<
        Dictionary<string, List<HwFirewallRule.Action>>
    >(AllowedFirewallsPath);

    private static string ReplacedKernelsPath => GetPathBesidePlugin("replaced-kernels.json");

    private static string AllowedFirewallsPath => GetPathBesidePlugin("allowed-firewalls.json");

    public void RecordKernel(string localIp)
    {
        if (!replacedKernels.ContainsKey(localIp))
        {
            replacedKernels[localIp] = kernels.Read(localIp);
            WriteJson(ReplacedKernelsPath, replacedKernels);
        }
    }

    public void RemoveRestoredKernel(string localIp, string content)
    {
        if (replacedKernels.TryGetValue(localIp, out string original) && original == content)
        {
            replacedKernels.Remove(localIp);
            WriteJson(ReplacedKernelsPath, replacedKernels);
        }
    }

    public void RecordFirewall(string localIp, List<HwFirewallRule.Action> actions)
    {
        if (!allowedFirewalls.ContainsKey(localIp))
        {
            allowedFirewalls[localIp] = actions;
            WriteJson(AllowedFirewallsPath, allowedFirewalls);
        }
    }

    public void Restore()
    {
        foreach (KeyValuePair<string, string> entry in replacedKernels)
        {
            kernels.Write(entry.Key, entry.Value);
        }
        replacedKernels.Clear();
        WriteJson(ReplacedKernelsPath, replacedKernels);

        if (allowedFirewalls.Count == 0)
        {
            return;
        }

        Router main = player.Computer.GetMainRouter();

        foreach (KeyValuePair<string, List<HwFirewallRule.Action>> entry in allowedFirewalls)
        {
            List<HwFirewallRule> rules = main.GetNetworkLan()
                .FindDevice(entry.Key)
                ?.GetDevice()
                ?.firewallRules;

            for (
                int index = 0;
                rules != null && index < rules.Count && index < entry.Value.Count;
                index++
            )
            {
                rules[index].action = entry.Value[index];
            }
        }

        Database.Singleton.SyncConfigOS(main);
        allowedFirewalls.Clear();
        WriteJson(AllowedFirewallsPath, allowedFirewalls);
    }

    private static string GetPathBesidePlugin(string name) =>
        Path.Combine(Path.GetDirectoryName(typeof(WorldRestore).Assembly.Location) ?? ".", name);

    private static T ReadJson<T>(string path)
        where T : class, new()
    {
        return File.Exists(path)
            ? JsonConvert.DeserializeObject<T>(File.ReadAllText(path)) ?? new T()
            : new T();
    }

    private static void WriteJson<T>(string path, ICollection<T> entries)
    {
        if (entries.Count == 0)
        {
            File.Delete(path);
        }
        else
        {
            File.WriteAllText(path, JsonConvert.SerializeObject(entries));
        }
    }
}
