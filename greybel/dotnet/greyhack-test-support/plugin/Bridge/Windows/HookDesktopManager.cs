using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading.Tasks;
using GreyHackMessageHook;
using GreyHackTestSupport.Plugin.Bridge.Connection;
using GreyHackTestSupport.Protocol.Provider;
using TMPro;
using UI.Dialogs;
using UnityEngine;
using UnityEngine.Rendering;
using UnityEngine.UI;

namespace GreyHackTestSupport.Plugin.Bridge.Windows;

internal sealed class HookDesktopManager(MainThread main)
{
    private const string TrayArea = "tray";
    private static readonly TimeSpan WindowTimeout = TimeSpan.FromSeconds(60);
    private static readonly TimeSpan PollInterval = TimeSpan.FromMilliseconds(50);

    private const int TrayMarginPixels = 24;

    private const string CutMark = " [cut]";

    public void Query(Requester requester, QueryHookRpc request)
    {
        main.Respond(requester, () => new Reply.HookState(ReadState()));
    }

    public void OpenPanel(Requester requester, OpenHookPanelRpc request)
    {
        main.Respond(
            requester,
            () =>
            {
                TrayIcon tray =
                    HookDesktop.GetTray()
                    ?? throw new InvalidOperationException("The desktop has no Greybel tray icon");
                tray.GetComponent<Button>().onClick.Invoke();
                return new Reply.HookState(ReadState());
            }
        );
    }

    public void PressPanelEntry(Requester requester, PressHookPanelEntryRpc request)
    {
        main.Respond(
            requester,
            () =>
            {
                TrayPanel panel =
                    HookDesktop.GetPanel()
                    ?? throw new InvalidOperationException("The Greybel tray panel is closed");
                List<Button> entries = FindJobs(panel);
                Button entry =
                    entries.Find(button =>
                        ReadJob(button).StartsWith(request.Label, StringComparison.Ordinal)
                    )
                    ?? throw new InvalidOperationException(
                        "The tray panel has no job starting with \""
                            + request.Label
                            + "\" among "
                            + string.Join(", ", entries.Select(ReadJob))
                    );
                entry.onClick.Invoke();
                return new Reply.HookState(ReadState());
            }
        );
    }

    public void PressButton(Requester requester, PressHookButtonRpc request)
    {
        main.Post(
            requester,
            async () =>
            {
                string name = HookButton.NamePrefix + request.Label;
                Button button = null;
                await WaitUntil(
                    () =>
                    {
                        HookWindowFrame window = FindWindow(request.Window);
                        button = window
                            ?.GetComponentsInChildren<Button>(true)
                            .FirstOrDefault(candidate =>
                                candidate.name == name && candidate.gameObject.activeInHierarchy
                            );
                        return button != null;
                    },
                    () =>
                        "No Greybel window \""
                        + request.Window
                        + "\" with a button \""
                        + request.Label
                        + "\"; open windows: "
                        + string.Join(", ", FindWindows().Select(GetId))
                );
                button.onClick.Invoke();
                requester.Reply(new Reply.HookState(ReadState()));
            }
        );
    }

    public void Capture(Requester requester, CaptureDesktopRpc request)
    {
        main.Post(
            requester,
            async () =>
            {
                RectTransform target = null;
                await WaitUntil(
                    () =>
                    {
                        target = FindArea(request.Area);
                        return request.Area.Length == 0 || target != null;
                    },
                    () => "Nothing on the desktop is \"" + request.Area + "\""
                );
                await Task.Delay(TimeSpan.FromMilliseconds(request.Delay));
                Canvas canvas = FindCanvas();
                using CanvasRender render = new CanvasRender(canvas);
                RectInt area = render.GetScreenArea((RectTransform)canvas.transform);
                if (request.Area == TrayArea)
                {
                    RectInt tray = render.GetScreenArea(target);
                    TrayPanel panel = HookDesktop.GetPanel();
                    if (panel != null)
                    {
                        tray = Unite(tray, render.GetScreenArea((RectTransform)panel.transform));
                    }
                    area = Expand(area, tray);
                }
                else if (target != null)
                {
                    area = render.GetScreenArea(target);
                }
                requester.Reply(
                    new Reply.WindowImage(
                        new WindowImageReply(
                            render.Read(area),
                            request.Area,
                            new ImageArea(0, 0, (uint)area.width, (uint)area.height)
                        )
                    )
                );
            }
        );
    }

    private static RectInt Unite(RectInt first, RectInt second)
    {
        int left = Math.Min(first.xMin, second.xMin);
        int bottom = Math.Min(first.yMin, second.yMin);
        int right = Math.Max(first.xMax, second.xMax);
        int top = Math.Max(first.yMax, second.yMax);
        return new RectInt(left, bottom, right - left, top - bottom);
    }

    private static RectInt Expand(RectInt screen, RectInt area)
    {
        int left = Math.Max(screen.xMin, area.xMin - TrayMarginPixels);
        int bottom = Math.Max(screen.yMin, area.yMin - TrayMarginPixels);
        int right = Math.Min(screen.xMax, area.xMax + TrayMarginPixels);
        int top = Math.Min(screen.yMax, area.yMax + TrayMarginPixels);
        return new RectInt(left, bottom, right - left, top - bottom);
    }

    private static RectTransform FindArea(string area)
    {
        if (area.Length == 0)
        {
            return null;
        }
        if (area == TrayArea)
        {
            return HookDesktop.GetTray()?.GetRect();
        }
        return (RectTransform)FindWindow(area)?.transform;
    }

    private static Canvas FindCanvas()
    {
        TrayIcon tray = HookDesktop.GetTray();
        if (tray != null)
        {
            return tray.GetComponentInParent<Canvas>().rootCanvas;
        }
        uDialog_TaskBar taskBar =
            UnityEngine.Object.FindObjectOfType<uDialog_TaskBar>()
            ?? throw new InvalidOperationException("The game shows no desktop");
        return taskBar.GetComponentInParent<Canvas>().rootCanvas;
    }

    private static HookStateReply ReadState()
    {
        TrayIcon tray = HookDesktop.GetTray();
        string badge = "";
        if (tray != null)
        {
            Transform marker = tray.transform.Find("Badge");
            if (marker != null && marker.gameObject.activeSelf)
            {
                badge = marker.GetComponentInChildren<TMP_Text>(true).text;
            }
        }
        TrayPanel panel = HookDesktop.GetPanel();
        var lines = new List<string>();
        var jobs = new List<string>();
        if (panel != null)
        {
            // Text truncation flags are valid only after layout and drawing.
            Canvas.ForceUpdateCanvases();
            List<Button> entries = FindJobs(panel);
            jobs.AddRange(entries.Select(ReadJob));
            foreach (TMP_Text text in panel.GetComponentsInChildren<TMP_Text>())
            {
                if (
                    text.text.Length > 0
                    && !entries.Any(entry => text.transform.IsChildOf(entry.transform))
                )
                {
                    lines.Add(ReadVisible(text));
                }
            }
        }
        List<HookWindowState> windows = FindWindows().Select(ReadWindow).ToList();
        uDialog_TaskBar taskBar = UnityEngine.Object.FindObjectOfType<uDialog_TaskBar>();
        List<string> taskbar =
            taskBar == null
                ? new List<string>()
                : taskBar.Tasks.Where(task => task != null).Select(task => task.TitleText).ToList();
        return new HookStateReply(
            tray != null,
            badge,
            lines,
            jobs,
            windows,
            taskbar,
            (uint)OnDemandRendering.renderFrameInterval
        );
    }

    private static HookWindowState ReadWindow(HookWindowFrame window)
    {
        Transform content = window.Viewport;
        var lines = new List<string>();
        var buttons = new List<string>();
        foreach (Graphic graphic in content.GetComponentsInChildren<Graphic>(true))
        {
            string text = ReadText(graphic);
            if (text.Length == 0 || !IsVisible(graphic.transform, content))
            {
                continue;
            }
            Button button = graphic.GetComponentInParent<Button>(true);
            if (button != null && button.transform.IsChildOf(content))
            {
                buttons.Add(text);
            }
            else
            {
                lines.Add(text);
            }
        }
        return new HookWindowState(
            GetId(window),
            window.Title.text,
            lines,
            buttons,
            !content.gameObject.activeSelf,
            window.transform.localScale.x,
            window.GetComponent<CanvasGroup>().alpha,
            window.IsCloseActive(),
            window.Animation
        );
    }

    private static bool IsVisible(Transform item, Transform content)
    {
        for (Transform node = item; node != null && node != content; node = node.parent)
        {
            if (!node.gameObject.activeSelf)
            {
                return false;
            }
        }
        return true;
    }

    private static List<Button> FindJobs(TrayPanel panel)
    {
        return panel
            .GetComponentsInChildren<Button>()
            .Where(button => button.name.StartsWith(TrayPanel.JobPrefix, StringComparison.Ordinal))
            .ToList();
    }

    private static string ReadJob(Button button)
    {
        return ReadVisible(button.transform.Find(TrayPanel.JobName).GetComponent<TMP_Text>())
            + HookStyle.Separator
            + ReadVisible(button.transform.Find(TrayPanel.JobState).GetComponent<TMP_Text>());
    }

    private static string ReadVisible(TMP_Text text)
    {
        return text.isTextTruncated || text.isTextOverflowing ? text.text + CutMark : text.text;
    }

    private static string ReadText(Graphic graphic)
    {
        return graphic switch
        {
            TMP_Text text => text.text,
            Text text => text.text,
            _ => "",
        };
    }

    private static List<HookWindowFrame> FindWindows()
    {
        return UnityEngine
            .Object.FindObjectsOfType<HookWindowFrame>()
            .OrderBy(window => window.transform.GetSiblingIndex())
            .ToList();
    }

    private static HookWindowFrame FindWindow(string id)
    {
        return FindWindows().Find(window => GetId(window) == id);
    }

    private static string GetId(HookWindowFrame window)
    {
        return window.name.Substring(HookWindow.NamePrefix.Length);
    }

    private static async Task WaitUntil(Func<bool> condition, Func<string> describe)
    {
        DateTime deadline = DateTime.UtcNow + WindowTimeout;
        while (!condition())
        {
            if (DateTime.UtcNow > deadline)
            {
                throw new TimeoutException(describe());
            }
            await Task.Delay(PollInterval);
        }
    }
}
