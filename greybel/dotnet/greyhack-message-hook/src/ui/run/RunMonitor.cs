using System.Threading.Tasks;
using TMPro;
using UnityEngine;

namespace GreyHackMessageHook
{
    /// <summary>
    /// A window on an in-game run: its state, the time since its start and a read-only projection of its terminal.
    /// Stop ends the run as Greybel's stop does; closing the window doesn't stop the run.
    /// </summary>
    public sealed class RunMonitor
    {
        public const string IdPrefix = "run:";
        private const float Width = 540f;

        private readonly ContextRegistry.ContextProcess process;
        private readonly ContextTerminal terminal;
        private readonly HookWindow window;
        private readonly TextMeshProUGUI state;
        private readonly TerminalProjection projection;
        private readonly HookButton button;
        private bool isComplete;

        public RunMonitor(ContextRegistry.ContextProcess process)
        {
            this.process = process;
            terminal = process.Terminal;
            window = new HookWindow(
                IdPrefix + process.ContextId,
                "Greybel" + HookStyle.Separator + process.ProgramName,
                Width,
                true,
                Close
            );
            RectTransform content = window.GetContent();
            state = HookStyle.CreateLabel(content, "State");
            projection = new TerminalProjection(
                content,
                terminal.GetSize(),
                Width - window.GetContentInset()
            );
            terminal.AddView(projection);
            window.SetEnd(projection.Dispose);
            button = new HookButton(window.GetButtonRow(), "Stop", Stop);
            window.SetPosition(new Vector2(0f, -40f));
            window.SetTick(Tick);
            Tick();
        }

        public string GetContextId()
        {
            return process.ContextId;
        }

        public bool IsOpen()
        {
            return window.IsOpen();
        }

        public void Focus()
        {
            window.Focus();
        }

        public void Close()
        {
            if (!window.IsOpen())
            {
                return;
            }
            terminal.RemoveView(projection);
            window.Close();
        }

        private void Stop()
        {
            string contextId = process.ContextId;
            Task.Run(() => ContextRegistry.Stop(contextId));
        }

        private void Tick()
        {
            RunPhase phase = process.GetPhase();
            state.text = RunStateLine.Create(phase, process.PauseLine, process.GetDuration());
            projection.Draw();
            if (!isComplete && (phase == RunPhase.End || phase == RunPhase.Failure))
            {
                isComplete = true;
                button.Change("Close", Close);
            }
        }
    }
}
