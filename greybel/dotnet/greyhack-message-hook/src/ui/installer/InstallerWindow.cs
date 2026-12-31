using System;
using System.Collections.Generic;
using GreyHackMessageHook.Deploy;
using TMPro;
using UnityEngine;
using UnityEngine.UI;

namespace GreyHackMessageHook
{
    public sealed class InstallerWindow
    {
        public const string IdPrefix = "installer:";
        public const string Title = "Greybel installer";
        private const float Width = 460f;
        private const float LabelWidth = 128f;
        private const float BarHeight = 22f;
        private const float RowSpacing = 10f;

        private readonly HookWindow window;
        private readonly InstallerProgress progress = new InstallerProgress();
        private readonly List<ProgressBar> bars = new List<ProgressBar>();
        private readonly HookButton button;

        public InstallerWindow(string sessionId, string title, Action cancel)
        {
            window = new HookWindow(
                IdPrefix + sessionId,
                string.IsNullOrEmpty(title) ? Title : Title + HookStyle.Separator + title,
                Width,
                false,
                cancel
            );
            RectTransform content = window.GetContent();
            foreach (InstallerStep step in progress.GetSteps())
            {
                bars.Add(CreateRow(content, step.Label));
            }
            button = new HookButton(window.GetButtonRow(), "Cancel", cancel);
            window.SetPosition(new Vector2(0f, 120f));
            Show();
        }

        public InstallerProgress GetProgress()
        {
            return progress;
        }

        public bool IsOpen()
        {
            return window.IsOpen();
        }

        public void Apply(Progress step)
        {
            progress.Apply(step);
            Show();
        }

        public void End(string errorMessage)
        {
            progress.End(errorMessage);
            if (!window.IsOpen())
            {
                return;
            }
            if (!progress.HasFailure())
            {
                Close();
                return;
            }
            button.Change("Close", Close);
            window.SetClose(null);
            Show();
        }

        public void Focus()
        {
            window.Focus();
        }

        public void Close()
        {
            window.Close();
        }

        private void Show()
        {
            if (!window.IsOpen())
            {
                return;
            }
            IReadOnlyList<InstallerStep> steps = progress.GetSteps();
            for (int index = 0; index < steps.Count; index++)
            {
                bars[index].Show(steps[index].GetFraction(), steps[index].Text);
            }
        }

        private static ProgressBar CreateRow(Transform parent, string label)
        {
            RectTransform row = HookStyle.CreateRect(parent, label, typeof(HorizontalLayoutGroup));
            var layout = row.GetComponent<HorizontalLayoutGroup>();
            layout.spacing = RowSpacing;
            layout.childAlignment = TextAnchor.MiddleLeft;
            layout.childControlWidth = true;
            layout.childControlHeight = true;
            layout.childForceExpandWidth = false;
            layout.childForceExpandHeight = false;
            TextMeshProUGUI text = HookStyle.CreateLabel(row, "Label");
            text.enableWordWrapping = false;
            text.text = label;
            var size = text.gameObject.AddComponent<LayoutElement>();
            size.minWidth = LabelWidth;
            size.preferredWidth = LabelWidth;
            return new ProgressBar(row, BarHeight);
        }
    }
}
