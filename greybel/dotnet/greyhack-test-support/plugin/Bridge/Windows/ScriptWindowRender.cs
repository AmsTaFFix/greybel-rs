using System;
using System.Collections.Generic;
using GreyHackTestSupport.Protocol.Provider;
using UI.Dialogs;
using UnityEngine;
using UnityEngine.EventSystems;

namespace GreyHackTestSupport.Plugin.Bridge.Windows;

internal static class ScriptWindowRender
{
    private const string PrefabPrefix = "Script";
    private const string CloneSuffix = "(Clone)";

    /// <summary>As a click or Tab does: an input field also activates for typing.</summary>
    public static void SetFocus(ScriptWindow window, string id)
    {
        ScriptWidget widget =
            Array.Find(
                window.content.GetComponentsInChildren<ScriptWidget>(true),
                candidate => candidate.GetId() == id
            ) ?? throw new InvalidOperationException("The script window has no widget " + id);
        if (widget.focus == null)
        {
            throw new InvalidOperationException("The widget " + id + " takes no focus");
        }
        window.SetFocus();
        widget.focus.Select();
    }

    public static ScriptWindowImageReply Render(ScriptWindow window, uDialog dialog)
    {
        Canvas canvas = dialog.GetComponentInParent<Canvas>().rootCanvas;
        using (CanvasRender render = new CanvasRender(canvas))
        {
            RectInt frame = render.GetScreenArea(dialog.RectTransform);
            RectInt image = GetUnion(frame, render.GetScreenArea(dialog.GO_Outline.rectTransform));
            var viewport = (RectTransform)window.content.parent;
            var widgets = new List<ScriptWidgetArea>();
            GameObject selection = EventSystem.current.currentSelectedGameObject;
            foreach (
                ScriptWidget widget in window.content.GetComponentsInChildren<ScriptWidget>(true)
            )
            {
                ScriptWidget parent = widget.transform.parent.GetComponent<ScriptWidget>();
                widgets.Add(
                    new ScriptWidgetArea(
                        widget.GetId(),
                        GetKind(widget),
                        parent == null ? "" : parent.GetId(),
                        ToImageArea(image, render.GetScreenArea((RectTransform)widget.transform)),
                        widget.gameObject.activeInHierarchy,
                        widget.group == null || widget.group.interactable,
                        selection != null && selection.transform.IsChildOf(widget.transform)
                    )
                );
            }
            return new ScriptWindowImageReply(
                render.Read(image),
                dialog.TitleText,
                new ImageArea(
                    (uint)image.xMin,
                    (uint)(render.ScreenHeight - image.yMax),
                    (uint)image.width,
                    (uint)image.height
                ),
                ToImageArea(image, frame),
                ToImageArea(image, render.GetScreenArea(viewport)),
                widgets
            );
        }
    }

    /// <summary>Widgets are instances of the prefabs <c>ScriptLabel</c> … <c>ScriptTextArea</c>.</summary>
    private static string GetKind(ScriptWidget widget)
    {
        string name = widget.gameObject.name;
        if (name.EndsWith(CloneSuffix, StringComparison.Ordinal))
        {
            name = name.Substring(0, name.Length - CloneSuffix.Length);
        }
        return name.StartsWith(PrefabPrefix, StringComparison.Ordinal)
            ? name.Substring(PrefabPrefix.Length)
            : name;
    }

    private static RectInt GetUnion(RectInt first, RectInt second)
    {
        int xMin = Math.Min(first.xMin, second.xMin);
        int yMin = Math.Min(first.yMin, second.yMin);
        return new RectInt(
            xMin,
            yMin,
            Math.Max(first.xMax, second.xMax) - xMin,
            Math.Max(first.yMax, second.yMax) - yMin
        );
    }

    /// <summary>Screen areas start at the bottom left, image areas at the top left.</summary>
    private static ImageArea ToImageArea(RectInt image, RectInt area) =>
        new ImageArea(
            (uint)Math.Max(0, area.xMin - image.xMin),
            (uint)Math.Max(0, image.yMax - area.yMax),
            (uint)area.width,
            (uint)area.height
        );
}
