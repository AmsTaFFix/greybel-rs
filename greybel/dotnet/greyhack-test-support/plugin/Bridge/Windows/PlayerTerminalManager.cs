using System;
using System.Threading.Tasks;
using GreyHackMessageHook;
using GreyHackMessageHook.TerminalExtension;
using GreyHackTestSupport.Plugin.Bridge.Connection;
using GreyHackTestSupport.Plugin.Bridge.Game;
using GreyHackTestSupport.Protocol.Provider;
using NetworkMessages;
using TerminalPoolSystem;
using UI.Dialogs;
using UnityEngine;
using UnityEngine.EventSystems;
using UnityEngine.UI;
using GameProtocol = GreyHackMessageHook.Protocol.Provider;

namespace GreyHackTestSupport.Plugin.Bridge.Windows;

internal sealed class PlayerTerminalManager(MainThread main)
{
    private static readonly TimeSpan OpenTimeout = TimeSpan.FromSeconds(30);
    private static readonly TimeSpan TitleTimeout = TimeSpan.FromSeconds(60);
    private static readonly TimeSpan PollInterval = TimeSpan.FromMilliseconds(50);

    /// <summary>The window's list lays out changed rows in its own updates after a command.</summary>
    private static readonly TimeSpan LayoutDelay = TimeSpan.FromMilliseconds(400);

    public void Run(Requester requester, RunInPlayerTerminalRpc request)
    {
        main.Post(
            requester,
            async () =>
            {
                Terminal terminal = await Open();
                int pid = terminal.GetPID();
                string folder = terminal.GetCurrentFolder();
                await Build(terminal, folder, request.ProgramName, request.Source);
                terminal.LaunchCommand(PosixPath.Join(folder, request.ProgramName));
                requester.Reply(new Reply.PlayerTerminal(new PlayerTerminalReply(pid)));
            }
        );
    }

    public void Capture(Requester requester, CapturePlayerTerminalRpc request)
    {
        main.Post(
            requester,
            async () =>
            {
                Terminal terminal = FindTerminal(request.Pid);
                uDialog dialog = terminal.GetComponentInParent<uDialog>();
                await WaitUntil(
                    () =>
                        dialog != null
                        && dialog.TitleText.StartsWith(request.Title, StringComparison.Ordinal),
                    TitleTimeout,
                    () =>
                        "The window's title stayed \""
                        + (dialog == null ? "closed" : dialog.TitleText)
                        + "\", not one starting with \""
                        + request.Title
                        + "\""
                );
                await Task.Delay(LayoutDelay);
                requester.Reply(new Reply.WindowImage(Render(terminal, dialog)));
            }
        );
    }

    public void CaptureScriptWindow(Requester requester, CaptureScriptWindowRpc request)
    {
        main.Post(
            requester,
            async () =>
            {
                Terminal terminal = FindTerminal(request.Pid);
                ScriptWindow window = null;
                uDialog dialog = null;
                await WaitUntil(
                    () =>
                    {
                        window = (ScriptWindow)GameField.TerminalScriptWindow.GetValue(terminal);
                        dialog = window == null ? null : window.GetComponentInParent<uDialog>();
                        return dialog != null
                            && dialog.isVisible
                            && dialog.TitleText.StartsWith(request.Title, StringComparison.Ordinal);
                    },
                    TitleTimeout,
                    () =>
                        dialog == null
                            ? "Terminal " + request.Pid + " shows no script window"
                            : "The script window's title stayed \""
                                + dialog.TitleText
                                + "\", not one starting with \""
                                + request.Title
                                + "\""
                );
                if (request.Focus.Length != 0)
                {
                    ScriptWindowRender.SetFocus(window, request.Focus);
                }
                await Task.Delay(LayoutDelay);
                requester.Reply(
                    new Reply.ScriptWindowImage(ScriptWindowRender.Render(window, dialog))
                );
            }
        );
    }

    /// <summary>
    /// <c>keydown:W</c> and <c>keyup:W</c> send a Unity key event to the terminal's <c>OnGUI</c>, as the keyboard does,
    /// so a key stays down until its key-up; the other forms call the terminal's poll-input methods directly.
    /// </summary>
    private const string KeyDownEvent = "keydown:";
    private const string KeyUpEvent = "keyup:";

    private const string ControlModifier = "ctrl+";

    private const string FocusChange = "focus:";

    public void SendKey(Requester requester, PressPlayerTerminalKeyRpc request)
    {
        main.Respond(
            requester,
            () =>
            {
                Terminal terminal = FindTerminal(request.Pid);
                string key = request.Key;
                if (key == LatencyKey)
                {
                    SendLatencyKey(terminal, request.Pid);
                    return new Reply.Application();
                }
                if (key.StartsWith(FocusChange, StringComparison.Ordinal))
                {
                    SelectableTerminal selectable = Array.Find(
                        UnityEngine.Object.FindObjectsOfType<SelectableTerminal>(),
                        candidate => candidate.terminal == terminal
                    );
                    if (selectable == null)
                    {
                        throw new InvalidOperationException(
                            $"terminal {request.Pid} has no SelectableTerminal"
                        );
                    }
                    EventSystem.current.SetSelectedGameObject(
                        key.Substring(FocusChange.Length) == "on" ? selectable.gameObject : null
                    );
                    return new Reply.Application();
                }
                if (
                    key.StartsWith(KeyDownEvent, StringComparison.Ordinal)
                    || key.StartsWith(KeyUpEvent, StringComparison.Ordinal)
                )
                {
                    SendKeyEvent(terminal, key);
                    return new Reply.Application();
                }
                if (key.StartsWith("up:", StringComparison.Ordinal))
                {
                    GameMethod.TerminalResetPollInput.Invoke(terminal, new object[] { true });
                    return new Reply.Application();
                }
                bool isTap = !key.StartsWith("down:", StringComparison.Ordinal);
                if (!isTap)
                {
                    key = key.Substring(5);
                }
                GameMethod.TerminalUpdatePollInput.Invoke(
                    terminal,
                    new object[] { KeyCode.None, key }
                );
                if (isTap)
                {
                    GameMethod.TerminalResetPollInput.Invoke(terminal, new object[] { true });
                }
                return new Reply.Application();
            }
        );
    }

    /// <summary>
    /// <c>timed</c> presses and releases a key whose character tells the program's clock at the press: U+4E00 plus
    /// the clock's milliseconds modulo 20,000, so the program computes the key's latency from <c>time</c>.
    /// </summary>
    private const string LatencyKey = "timed";
    private const int LatencyKeyBase = 0x4E00;
    private const long LatencyKeyPeriod = 20000;

    private static void SendLatencyKey(Terminal terminal, int pid)
    {
        HelperScript helper = PlayerServerEx.Current.greyScriptHelper.helperScript[pid];
        object program = GameMethod.AppLauncherProgram.GetValue(helper.GetAppLauncher());
        var interpreter = (GreyInterpreter)
            program.GetType().GetField("interpreter").GetValue(program);
        long milliseconds = (long)
            Math.Floor(interpreter.vm.GetRuntimeClock().Elapsed.TotalSeconds * 1000);
        char character = (char)(LatencyKeyBase + milliseconds % LatencyKeyPeriod);
        Event.current = new Event
        {
            type = EventType.KeyDown,
            keyCode = KeyCode.A,
            character = character,
        };
        GameMethod.TerminalOnGui.Invoke(terminal, Array.Empty<object>());
        Event.current = new Event { type = EventType.KeyUp, keyCode = KeyCode.A };
        GameMethod.TerminalOnGui.Invoke(terminal, Array.Empty<object>());
    }

    /// <summary>A key-down of a letter carries its character, as Unity's key-down events of typed keys do.</summary>
    private static void SendKeyEvent(Terminal terminal, string key)
    {
        bool isDown = key.StartsWith(KeyDownEvent, StringComparison.Ordinal);
        string name = key.Substring((isDown ? KeyDownEvent : KeyUpEvent).Length);
        bool isControl = name.StartsWith(ControlModifier, StringComparison.Ordinal);
        if (isControl)
        {
            name = name.Substring(ControlModifier.Length);
        }
        var keyCode = (KeyCode)Enum.Parse(typeof(KeyCode), name);
        var current = new Event
        {
            type = isDown ? EventType.KeyDown : EventType.KeyUp,
            keyCode = keyCode,
            modifiers = isControl ? EventModifiers.Control : EventModifiers.None,
        };
        if (isDown && !isControl && keyCode >= KeyCode.A && keyCode <= KeyCode.Z)
        {
            current.character = (char)('a' + (keyCode - KeyCode.A));
        }
        Event.current = current;
        GameMethod.TerminalOnGui.Invoke(terminal, Array.Empty<object>());
    }

    public void ToggleRegion(Requester requester, TogglePlayerTerminalRegionRpc request)
    {
        main.Respond(
            requester,
            () =>
            {
                Terminal terminal = FindTerminal(request.Pid);
                foreach (Button button in terminal.GetComponentsInChildren<Button>(true))
                {
                    if (button.name == RegionBar.ToggleName)
                    {
                        button.onClick.Invoke();
                        return new Reply.Application();
                    }
                }
                throw new InvalidOperationException("The Terminal has no region toggle");
            }
        );
    }

    public void Close(Requester requester, ClosePlayerTerminalRpc request)
    {
        main.Respond(
            requester,
            () =>
            {
                FindTerminal(request.Pid).CloseTaskBar();
                return new Reply.Application();
            }
        );
    }

    /// <summary>As the start menu's Terminal entry does (<c>ItemMainMenu.OnClick</c>).</summary>
    private static async Task<Terminal> Open()
    {
        TaskCompletionSource<Terminal> newTerminal = new TaskCompletionSource<Terminal>();
        NewWindowEventHandler listener = window =>
        {
            if (window is Terminal terminal && !terminal.IsInternalBash())
            {
                newTerminal.TrySetResult(terminal);
            }
        };
        WindowHandler.AddNewWindowListener(listener);
        try
        {
            InternalBash.Singleton.ProcesaLinea("Terminal.exe");
            if (await Task.WhenAny(newTerminal.Task, Task.Delay(OpenTimeout)) != newTerminal.Task)
            {
                throw new TimeoutException("No Terminal window opened");
            }
            Terminal terminal = newTerminal.Task.Result;
            await WaitUntil(
                terminal.IsBashReady,
                OpenTimeout,
                () => "The Terminal's bash never waited for a command"
            );
            return terminal;
        }
        finally
        {
            WindowHandler.RemoveNewWindowListener(listener);
        }
    }

    /// <summary>As the code editor's build button does (<c>GreyScriptHelperServer.BuildScriptServerRpc</c>).</summary>
    private static async Task Build(Terminal terminal, string folder, string name, string source)
    {
        int pid = terminal.GetPID();
        Task<Typeport.Duplex.Message> result = Proxy.WaitForMessage(
            message =>
                message is GameProtocol.ShowNotificationClientRpc notification
                    && notification.WindowPid == pid
                || message is GameProtocol.CloseConnectionClientRpc connection
                    && connection.TerminalPid == pid,
            (int)OpenTimeout.TotalMilliseconds
        );
        PlayerClient.Singleton.SendData(
            new MessageServer(
                IdServer.BuildScriptServerRpc,
                folder,
                name,
                CompressString.StringCompressor.Zip(source),
                false,
                terminal.GetActiveUser(),
                pid
            )
        );
        switch (await result)
        {
            case null:
                throw new TimeoutException("The build of " + name + " didn't finish");
            case GameProtocol.CloseConnectionClientRpc failure:
                throw new InvalidOperationException(
                    "The build of " + name + " failed: " + failure.Message
                );
        }
    }

    private static Terminal FindTerminal(int pid)
    {
        return PlayerClient.Singleton.player.GetVentana(pid) as Terminal
            ?? throw new InvalidOperationException("No Terminal window has PID " + pid);
    }

    private static async Task WaitUntil(Func<bool> condition, TimeSpan time, Func<string> describe)
    {
        DateTime deadline = DateTime.UtcNow + time;
        while (!condition())
        {
            if (DateTime.UtcNow > deadline)
            {
                throw new TimeoutException(describe());
            }
            await Task.Delay(PollInterval);
        }
    }

    private static WindowImageReply Render(Terminal terminal, uDialog dialog)
    {
        Canvas canvas = dialog.GetComponentInParent<Canvas>().rootCanvas;
        var content = (RectTransform)
            terminal.GetComponentInChildren<TerminalListAdapter>().transform.parent;
        using (CanvasRender render = new CanvasRender(canvas))
        {
            RectInt window = render.GetScreenArea(dialog.RectTransform);
            RectInt text = render.GetScreenArea(content);
            return new WindowImageReply(
                render.Read(window),
                dialog.TitleText,
                new ImageArea(
                    (uint)Math.Max(0, text.xMin - window.xMin),
                    (uint)Math.Max(0, window.yMax - text.yMax),
                    (uint)text.width,
                    (uint)text.height
                )
            );
        }
    }
}
