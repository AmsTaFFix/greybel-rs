using System.Collections.Generic;
using Miniscript;

namespace GreyHackMessageHook
{
    public static class VariableStateMapFactory
    {
        public static Dictionary<string, string> Create(List<ValMap> valMaps)
        {
            Dictionary<string, string> states = new Dictionary<string, string>();

            foreach (var valMap in valMaps)
            {
                if (valMap == null)
                    continue;
                foreach (Value key in valMap.Keys)
                {
                    if (key == null || !valMap.map.ContainsKey(key))
                        continue;
                    Value value = valMap.map[key];
                    states[key.ToString(null)] = value == null ? "null" : value.CodeForm(null, 1);
                }
            }

            return states;
        }
    }
}
