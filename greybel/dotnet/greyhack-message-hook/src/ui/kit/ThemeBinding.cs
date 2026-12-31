using System;
using UnityEngine;

namespace GreyHackMessageHook
{
    public sealed class ThemeBinding : MonoBehaviour
    {
        private Action<UI_Theme> apply;

        public static void Bind(GameObject owner, Action<UI_Theme> apply)
        {
            ThemeBinding binding = owner.AddComponent<ThemeBinding>();
            binding.apply = apply;
            apply(HookStyle.GetTheme());
        }

        public static void ApplyAll(UI_Theme theme)
        {
            foreach (ThemeBinding binding in FindObjectsOfType<ThemeBinding>())
            {
                binding.Apply(theme);
            }
        }

        public void Apply(UI_Theme theme)
        {
            apply(theme);
        }
    }
}
