using System;
using System.Collections;
using System.Collections.Generic;
using System.Diagnostics;
using BepInEx;
using GreyHackMessageHook.Game;
using GreyHackMessageHook.Protocol.Provider;
using GreyHackMessageHook.TerminalExtension;
using NetworkMessages;
using UnityEngine;
#if BEPINEX6
using BepInEx.Unity.Mono;
#endif

namespace GreyHackMessageHook
{
    /// <summary>
    /// Stands in for the game <c>Terminal</c> for a windowless program, sending the same server responses.
    /// </summary>
    public class ContextTerminal : ITerminalDisplay
    {
        private const int BytesPerSpeed = 125000;

        private readonly int pid;
        private readonly string contextId;
        private readonly List<OutputEvent> output = new List<OutputEvent>();
        private readonly Stopwatch clock = Stopwatch.StartNew();
        private string currentFolder;
        private string activeUser;
        private Coroutine download;
        private Coroutine decipher;
        private Aireplay aireplay;
        private TerminalMirror mirror;
        private int mirrorWidth;
        private int mirrorHeight;
        private Vector2Int programSize;
        private Vector2Int? restoreSize;
        private bool frames;
        private readonly FrameImageSchedule imageSchedule = new FrameImageSchedule();
        private bool hasFrameReport;
        private long frameLayoutMicroseconds;
        private int frameCharacterCount;
        private long frameExtensionMicroseconds;
        private int frameCommandCharacterCount;
        private int frameShowCount;
        private bool hasScrollLock;
        private RegionLayout region = RegionLayout.Empty;
        private readonly List<ITerminalView> views = new List<ITerminalView>();

        public ContextTerminal(int pid, string contextId, string currentFolder, string activeUser)
        {
            this.pid = pid;
            this.contextId = contextId;
            this.currentFolder = currentFolder;
            this.activeUser = activeUser;
        }

        public void ResumeDownload(long size, int multSpeedDisk, int processes)
        {
            if (download == null)
            {
                download = Start(
                    Download(size, multSpeedDisk * BytesPerSpeed / processes, isFailure: false)
                );
            }
        }

        public void ResumeDownloadFailure(long size, int multSpeedDisk, int processes)
        {
            if (download == null)
            {
                download = Start(
                    Download(size, multSpeedDisk * BytesPerSpeed / (processes + 1), isFailure: true)
                );
            }
        }

        public void ResumeDecipher(float seconds)
        {
            if (decipher == null)
            {
                decipher = Start(RunDecipher(seconds, typeError: 0));
            }
        }

        public void ResumeProcessFailure(float seconds, int typeError)
        {
            decipher = Start(RunDecipher(seconds, typeError));
        }

        public void ResumeAireplay(
            List<ServerMap.HelperRoutersCercanos> routers,
            bool isLan,
            string origPublicIp,
            string bssid,
            string essid,
            int maxAcks
        )
        {
            Aireplay capture = new Aireplay(origPublicIp, bssid, essid);

            if (!isLan)
            {
                ServerMap.HelperRoutersCercanos router = routers.Find(item =>
                    item.bssid.Equals(bssid)
                );

                if (router == null)
                {
                    return;
                }

                capture.Power = 100 - (int)(router.distancia * 100f / 0.5f);
            }

            aireplay = capture;
            capture.Routine = Start(CollectData(capture, maxAcks));
        }

        public void SetFolder(string folder)
        {
            currentFolder = folder;
        }

        public void SetConnection(string user, string folder)
        {
            activeUser = user;
            currentFolder = folder;
        }

        public void Cancel()
        {
            if (download != null || decipher != null || aireplay != null)
            {
                CancelCommand();
            }
        }

        private IEnumerator Download(long size, int speed, bool isFailure)
        {
            int target = isFailure ? UnityEngine.Random.Range(0, 50) : 100;
            float percent = 0f;

            while (percent < target)
            {
                percent = size > 0 ? percent + speed * 100f / size * Time.deltaTime : 100f;

                yield return null;
            }

            if (isFailure)
            {
                Print("<color=red>" + TranslationManager.GetText("IO_ERROR") + "</color>");
                CancelCommand();
                yield break;
            }

            download = null;

            MessageServer end = new MessageServer(IdServer.EndDownloadServerRpc, pid, true);
            Send(end);
        }

        private IEnumerator RunDecipher(float seconds, int typeError)
        {
            yield return new WaitForSeconds(0.25f);
            yield return FrameEnd.Wait();

            int target = typeError == 0 ? 100 : UnityEngine.Random.Range(1, 20);
            float percent = 0f;

            while (percent < target)
            {
                percent += 100f / seconds * Time.deltaTime;

                yield return null;
            }

            decipher = null;

            if (target < 100)
            {
                // A forced restart reboots after its screen closes; a kernel panic displays only a window.
                if (typeError == 3)
                {
                    InternalBash.Singleton.RebootSystem(goToMainMenu: false, waitTime: false);
                }

                Print(
                    "<color=red>Process crashed: Fatal error 0x0000F0"
                        + UnityEngine.Random.Range(0, 10)
                        + "\nWarning: Unstable system.</color>"
                );
                CancelCommand();
                yield break;
            }

            MessageServer end = new MessageServer(IdServer.EndDecipherServerRpc, pid);
            Send(end);
        }

        private IEnumerator CollectData(Aireplay capture, int maxAcks)
        {
            yield return new WaitForSeconds(0.75f);

            while (capture.Packets < int.MaxValue)
            {
                capture.Acks += UnityEngine.Random.Range(0, capture.Power * 150 / 100 + 1);
                capture.Line =
                    "Read " + capture.Packets + " packets (got " + capture.Acks + " ACKs)";

                yield return new WaitForSeconds(0.5f);

                if (maxAcks != -1 && capture.Acks > maxAcks)
                {
                    aireplay = null;
                    FinishAireplay(capture, cancelCommand: false);
                    yield break;
                }

                capture.Packets += UnityEngine.Random.Range(25, 250);
            }
        }

        private void FinishAireplay(Aireplay capture, bool cancelCommand)
        {
            // The terminal replaces this line while reading; program output retains only its final position.
            if (capture.Line != null)
            {
                Print(capture.Line);
            }

            MessageServer fileCap = new MessageServer(
                IdServer.FileCapServerRpc,
                capture.OrigPublicIp,
                currentFolder,
                capture.Power,
                capture.Acks,
                capture.Bssid,
                capture.Essid,
                activeUser,
                pid,
                cancelCommand
            );
            Send(fileCap);
        }

        private void CancelCommand()
        {
            MessageServer cancelDecipher = new MessageServer(IdServer.CancelDecipherServerRpc, pid);
            Send(cancelDecipher);

            if (download != null)
            {
                Stop(download);
                download = null;

                MessageServer cancelDownload = new MessageServer(
                    IdServer.CancelDownloadServerRpc,
                    pid
                );
                Send(cancelDownload);
            }
            else if (decipher != null)
            {
                Stop(decipher);
                decipher = null;
            }
            else if (aireplay != null)
            {
                Aireplay capture = aireplay;

                aireplay = null;
                FinishAireplay(capture, cancelCommand: true);
                Stop(capture.Routine);
            }
            else
            {
                MessageServer cancelScript = new MessageServer(IdServer.CancelScriptServerRpc, pid);
                Send(cancelScript);
            }
        }

        public void AddText(string text, bool replace)
        {
            AppendOutput(text, replace);
        }

        public void ReceivePrint()
        {
            RequestFrameReport();
        }

        public void RemoveLines(int count)
        {
            AddLineCommand(new Command.RemoveLines((uint)Math.Max(0, count)));
        }

        public void ReplaceLine(int index, string text)
        {
            AddLineCommand(new Command.ReplaceLine((uint)Math.Max(0, index), text));
        }

        public void ClearLines() { }

        public void ShowRegion(RegionLayout regionLayout, bool hasNewFrame)
        {
            region = regionLayout;
            mirror?.ShowRegion(regionLayout);
            foreach (ITerminalView view in views)
            {
                view.ShowRegion(regionLayout);
            }
        }

        public void SetScrollLock(bool lockScroll)
        {
            hasScrollLock = lockScroll;
            mirror?.SetScrollLock(lockScroll);
            foreach (ITerminalView view in views)
            {
                view.SetScrollLock(lockScroll);
            }
        }

        /// <summary>
        /// Replays the output so far into <paramref name="view"/>, which then receives the output that follows.
        /// </summary>
        public void AddView(ITerminalView view)
        {
            view.SetScrollLock(hasScrollLock);
            foreach (OutputEvent item in output)
            {
                Replay(view, item);
            }
            view.ShowRegion(region);
            views.Add(view);
        }

        public void RemoveView(ITerminalView view)
        {
            views.Remove(view);
        }

        public Vector2Int GetSize()
        {
            if (mirrorWidth == 0 || mirrorHeight == 0)
            {
                return Vector2Int.RoundToInt(TerminalArea.MeasureDefaultArea());
            }
            return new Vector2Int(mirrorWidth, mirrorHeight);
        }

        public Vector2Int GetTextSize()
        {
            Vector2Int size = GetSize();
            return new Vector2Int(size.x, Mathf.RoundToInt(region.GetTextHeightPixels(size.y)));
        }

        /// <summary>Images use this size instead of the size in their requests.</summary>
        public void Resize(int width, int height)
        {
            restoreSize = null;
            ApplyProgramSize(
                new Vector2Int(
                    Math.Max(1, Math.Min(width, 4000)),
                    Math.Max(1, Math.Min(height, 4000))
                )
            );
        }

        public void SetMaximization(bool maximize)
        {
            if (maximize && restoreSize == null)
            {
                Vector2Int area = Vector2Int.RoundToInt(TerminalArea.MeasureMaximumArea());
                if (area == Vector2Int.zero)
                {
                    return;
                }
                restoreSize = GetSize();
                ApplyProgramSize(area);
            }
            else if (!maximize && restoreSize != null)
            {
                Vector2Int previous = restoreSize.Value;
                restoreSize = null;
                ApplyProgramSize(previous);
            }
        }

        public bool IsMaximizeAnimating()
        {
            return false;
        }

        public void Move(int x, int y) { }

        public void SetTitle(string text) { }

        public void Release()
        {
            ShowRegion(RegionLayout.Empty, false);
        }

        public void AddOutput(string text, bool replace)
        {
            AppendOutput(text, replace);
            ReceivePrint();
        }

        private void AppendOutput(string text, bool replace)
        {
            output.Add(new OutputEvent { Text = text, Replace = replace });
            foreach (ITerminalView view in views)
            {
                view.AddText(text, replace);
            }
            if (mirror != null)
            {
                long start = Stopwatch.GetTimestamp();
                mirror.AddText(text, replace);
                frameLayoutMicroseconds +=
                    (Stopwatch.GetTimestamp() - start) * 1000000L / Stopwatch.Frequency;
                frameCharacterCount += text.Length;
            }
        }

        public void ClearOutput()
        {
            output.Clear();
            output.Add(new OutputEvent { Clear = true });
            mirror?.ClearScreen();
            foreach (ITerminalView view in views)
            {
                view.ClearScreen();
            }
            RequestFrameReport();
        }

        public byte[] ConfigureFrames(int width, int height, bool enableFrames)
        {
            byte[] png = Capture(width, height);
            frames = enableFrames;
            imageSchedule.Start();
            return png;
        }

        public byte[] Capture(int width, int height)
        {
            if (programSize == Vector2Int.zero)
            {
                EnsureMirror(width, height);
            }
            else
            {
                EnsureMirror(programSize.x, programSize.y);
            }
            long start = Stopwatch.GetTimestamp();
            byte[] png = mirror.Capture(region);
            imageSchedule.ReportImage(start, Stopwatch.GetTimestamp());
            return png;
        }

        public long GetTimeMicroseconds()
        {
            return clock.ElapsedTicks * 1000000L / Stopwatch.Frequency;
        }

        public bool HasCapture()
        {
            return mirror != null;
        }

        public void AddExtensionTime(
            long extensionMicroseconds,
            int commandCharacterCount,
            int showCount
        )
        {
            frameExtensionMicroseconds += extensionMicroseconds;
            frameCommandCharacterCount += commandCharacterCount;
            frameShowCount += showCount;
        }

        public void PublishFinalImage()
        {
            if (mirror == null)
            {
                return;
            }

            try
            {
                byte[] png = mirror.Capture(region);

                PublishFrameReport(frames ? png : null, null);
                Proxy.Publish(new TerminalImageRpc(contextId, GetTimeMicroseconds(), png, ""));
            }
            catch (Exception error)
            {
                Proxy.Publish(new TerminalImageRpc(contextId, 0, new byte[0], error.Message));
            }
        }

        public void Dispose()
        {
            foreach (ITerminalView view in views)
            {
                view.Detach();
            }
            views.Clear();
            frames = false;
            mirror?.Dispose();
            mirror = null;
            TerminalExtensionHost.Remove(pid);
        }

        private void AddLineCommand(Command command)
        {
            output.Add(new OutputEvent { Command = command });
            ExecuteLineCommand(command);
            foreach (ITerminalView view in views)
            {
                Replay(view, new OutputEvent { Command = command });
            }
        }

        private void ExecuteLineCommand(Command command)
        {
            if (mirror == null)
            {
                return;
            }
            switch (command)
            {
                case Command.RemoveLines remove:
                    mirror.RemoveLines((int)Math.Min(remove.Count, int.MaxValue));
                    break;
                case Command.ReplaceLine replace:
                    mirror.ReplaceLine((int)Math.Min(replace.Index, int.MaxValue), replace.Text);
                    break;
            }
        }

        private static void Replay(ITerminalView view, OutputEvent item)
        {
            switch (item.Command)
            {
                case Command.RemoveLines remove:
                    view.RemoveLines((int)Math.Min(remove.Count, int.MaxValue));
                    return;
                case Command.ReplaceLine replace:
                    view.ReplaceLine((int)Math.Min(replace.Index, int.MaxValue), replace.Text);
                    return;
            }
            if (item.Clear)
            {
                view.ClearScreen();
            }
            else if (item.Command == null)
            {
                view.AddText(item.Text, item.Replace);
            }
        }

        /// <summary>A zero size returns images to the size their requests name.</summary>
        private void ApplyProgramSize(Vector2Int size)
        {
            programSize = size;
            if (size == Vector2Int.zero)
            {
                return;
            }
            if (mirror == null)
            {
                mirrorWidth = size.x;
                mirrorHeight = size.y;
                return;
            }
            EnsureMirror(size.x, size.y);
        }

        private void EnsureMirror(int width, int height)
        {
            if (mirror != null && mirrorWidth == width && mirrorHeight == height)
            {
                return;
            }

            mirror?.Dispose();
            mirror = new TerminalMirror(width, height, false);
            imageSchedule.ReportNewTerminal();
            mirror.SetScrollLock(hasScrollLock);
            mirrorWidth = width;
            mirrorHeight = height;
            foreach (OutputEvent item in output)
            {
                if (item.Command != null)
                {
                    ExecuteLineCommand(item.Command);
                }
                else if (item.Clear)
                {
                    mirror.ClearScreen();
                }
                else
                {
                    mirror.AddText(item.Text, item.Replace);
                }
            }
        }

        /// <summary>
        /// Reports after the game frame's prints; a terminal capture provides layout and terminal-extension
        /// measurements.
        /// </summary>
        private void RequestFrameReport()
        {
            if (hasFrameReport)
            {
                return;
            }

            hasFrameReport = true;
            Start(ReportFrame());
        }

        private IEnumerator ReportFrame()
        {
            yield return FrameEnd.Wait();

            byte[] png = null;
            long? captureMicroseconds = null;
            if (
                frames
                && mirror != null
                && hasFrameReport
                && imageSchedule.IsDue(Stopwatch.GetTimestamp())
            )
            {
                long start = Stopwatch.GetTimestamp();
                try
                {
                    png = mirror.Capture(region);
                }
                catch (Exception error)
                {
                    Logger.LogError("Terminal frame capture failed: " + error);
                }
                long end = Stopwatch.GetTimestamp();
                imageSchedule.ReportImage(start, end);
                captureMicroseconds = png == null ? (long?)null : ToMicroseconds(end - start);
            }
            PublishFrameReport(png, captureMicroseconds);
        }

        private static long ToMicroseconds(long ticks)
        {
            return ticks * 1000000L / Stopwatch.Frequency;
        }

        /// <summary>Layout and terminal-extension measurements require the off-screen terminal.</summary>
        private void PublishFrameReport(byte[] png, long? captureMicroseconds)
        {
            if (!hasFrameReport)
            {
                return;
            }

            hasFrameReport = false;
            bool hasMeasurements = mirror != null;
            Proxy.Publish(
                new TerminalFrameRpc(
                    contextId,
                    GetTimeMicroseconds(),
                    hasMeasurements ? frameLayoutMicroseconds : null,
                    hasMeasurements ? frameCharacterCount : null,
                    hasMeasurements ? frameExtensionMicroseconds : null,
                    hasMeasurements ? frameCommandCharacterCount : null,
                    hasMeasurements ? frameShowCount : null,
                    png,
                    captureMicroseconds
                )
            );
            frameLayoutMicroseconds = 0;
            frameCharacterCount = 0;
            frameExtensionMicroseconds = 0;
            frameCommandCharacterCount = 0;
            frameShowCount = 0;
        }

        private void Print(string line)
        {
            Proxy.Deliver(new PrintSentClientRpc(StringCompressor.Zip(line), false, pid));
        }

        private static void Send(MessageServer message)
        {
            Proxy.GetPlayerClient()?.SendData(message);
        }

        private static Coroutine Start(IEnumerator routine)
        {
            return ThreadingHelper.Instance.StartCoroutine(routine);
        }

        private static void Stop(Coroutine routine)
        {
            if (routine != null)
            {
                ThreadingHelper.Instance.StopCoroutine(routine);
            }
        }

        private struct OutputEvent
        {
            public string Text;
            public bool Replace;
            public bool Clear;
            public Command Command;
        }

        private sealed class Aireplay
        {
            public readonly string OrigPublicIp;
            public readonly string Bssid;
            public readonly string Essid;
            public int Power = 100;
            public int Packets;
            public int Acks;

            public string Line;
            public Coroutine Routine;

            public Aireplay(string origPublicIp, string bssid, string essid)
            {
                OrigPublicIp = origPublicIp;
                Bssid = bssid;
                Essid = essid;
            }
        }
    }
}
