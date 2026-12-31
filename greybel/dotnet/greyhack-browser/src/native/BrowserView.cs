using System;
using System.Text;
using Unity.Collections.LowLevel.Unsafe;
using UnityEngine;

namespace GreyHackBrowser.Native
{
    internal sealed unsafe class BrowserView : IDisposable
    {
        public readonly uint Id;

        public Texture2D Texture { get; private set; }
        public bool IsDisposalComplete { get; private set; }

        /// <summary>The flag identifies commands dispatched during plugin mouse or keyboard input.</summary>
        public event Action<string, string, bool> Command;

        /// <summary>The integer is Ultralight's <c>ULCursor</c>.</summary>
        public event Action<int> CursorChange;

        private readonly ClipboardWriteGate clipboardWrites = new ClipboardWriteGate();

        private BrowserView(uint id, int width, int height)
        {
            Id = id;
            Texture = new Texture2D(width, height, TextureFormat.BGRA32, false);
        }

        /// <summary>The bootstrap function receives <c>send(name, argument)</c> and runs before page scripts.</summary>
        public static BrowserView Create(int width, int height, string bootstrap)
        {
            byte[] bytes = Encoding.UTF8.GetBytes(bootstrap);
            uint id;

            fixed (byte* data = bytes)
                id = NativeMethods.greyhack_browser_view_create(
                    (uint)width,
                    (uint)height,
                    data,
                    (nuint)bytes.Length
                );

            if (id == 0)
                return null;

            var view = new BrowserView(id, width, height);

            BrowserBridge.Add(view);
            return view;
        }

        public void LoadHtml(string html)
        {
            byte[] bytes = Encoding.UTF8.GetBytes(html);

            fixed (byte* data = bytes)
                NativeMethods.greyhack_browser_view_load_html(Id, data, (nuint)bytes.Length);
        }

        /// <summary>Runs the script once the page's DOM is ready.</summary>
        public void EvaluateScript(string script)
        {
            byte[] bytes = Encoding.UTF8.GetBytes(script);

            fixed (byte* data = bytes)
                NativeMethods.greyhack_browser_view_evaluate_script(Id, data, (nuint)bytes.Length);
        }

        public void Resize(int width, int height) =>
            NativeMethods.greyhack_browser_view_resize(Id, (uint)width, (uint)height);

        public void FireMouse(BrowserMouseAction action, int x, int y, BrowserMouseButton button) =>
            NativeMethods.greyhack_browser_view_mouse_event(Id, (uint)action, x, y, (uint)button);

        public void FireScroll(BrowserScrollUnit unit, int deltaX, int deltaY, int x, int y) =>
            NativeMethods.greyhack_browser_view_scroll_event(Id, (uint)unit, deltaX, deltaY, x, y);

        /// <summary>A paste during the event reads <paramref name="clipboard"/>; pages read no clipboard otherwise.</summary>
        public void FireKey(
            BrowserKeyAction action,
            int virtualKeyCode,
            BrowserKeyModifier modifiers,
            char character,
            string clipboard = null,
            bool authorizeClipboardWrite = false
        )
        {
            ulong operation = authorizeClipboardWrite
                ? clipboardWrites.CreateOperation(Time.unscaledTimeAsDouble)
                : 0;

            if (clipboard == null)
            {
                NativeMethods.greyhack_browser_view_key_event(
                    Id,
                    (uint)action,
                    virtualKeyCode,
                    (uint)modifiers,
                    character,
                    null,
                    0,
                    operation
                );
                return;
            }

            byte[] bytes = Encoding.UTF8.GetBytes(clipboard);

            fixed (byte* data = bytes)
                NativeMethods.greyhack_browser_view_key_event(
                    Id,
                    (uint)action,
                    virtualKeyCode,
                    (uint)modifiers,
                    character,
                    data,
                    (nuint)bytes.Length,
                    operation
                );
        }

        public void SetFocus(bool hasFocus) =>
            NativeMethods.greyhack_browser_view_set_focus(Id, hasFocus);

        public bool UpdateTexture()
        {
            BrowserFrame frame;
            var status = CopyFrame(&frame);

            if (status == BrowserFrameStatus.SizeMismatch && frame.width > 0 && frame.height > 0)
            {
                UnityEngine.Object.Destroy(Texture);
                Texture = new Texture2D(
                    (int)frame.width,
                    (int)frame.height,
                    TextureFormat.BGRA32,
                    false
                );
                status = CopyFrame(&frame);
            }

            if (status != BrowserFrameStatus.NewFrame)
                return false;

            Texture.Apply(false);
            return true;
        }

        internal void Receive(BrowserEvent browserEvent)
        {
            switch (browserEvent.kind)
            {
                case BrowserEventKind.Clipboard:
                    if (clipboardWrites.Accept(browserEvent.operation, Time.unscaledTimeAsDouble))
                        GUIUtility.systemCopyBuffer = BrowserBridge.Read(browserEvent.text);
                    else
                        Plugin.Log.LogDebug(
                            "Ignored a clipboard write without a Copy or Cut operation"
                        );

                    break;
                case BrowserEventKind.Command:
                    Command?.Invoke(
                        BrowserBridge.Read(browserEvent.name),
                        BrowserBridge.Read(browserEvent.argument),
                        browserEvent.is_trusted
                    );
                    break;
                case BrowserEventKind.Cursor:
                    CursorChange?.Invoke(browserEvent.cursor);
                    break;
                case BrowserEventKind.Console
                    when (BrowserMessageLevel)browserEvent.level == BrowserMessageLevel.Error:
                    Plugin.Log.LogWarning(
                        $"Page script error: {BrowserBridge.Read(browserEvent.message)} ({BrowserBridge.Read(browserEvent.source)}:{browserEvent.line}:{browserEvent.column})"
                    );
                    break;
            }
        }

        private BrowserFrameStatus CopyFrame(BrowserFrame* frame)
        {
            var pixels = Texture.GetRawTextureData<byte>();

            return NativeMethods.greyhack_browser_view_copy_frame(
                Id,
                (byte*)NativeArrayUnsafeUtility.GetUnsafePtr(pixels),
                (uint)Texture.width,
                (uint)Texture.height,
                frame
            );
        }

        public void Dispose()
        {
            if (IsDisposalComplete)
                return;

            IsDisposalComplete = true;
            BrowserBridge.Remove(this);
            NativeMethods.greyhack_browser_view_destroy(Id);
            UnityEngine.Object.Destroy(Texture);
        }
    }
}
