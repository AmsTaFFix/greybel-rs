using System.Reflection;
using System.Runtime.InteropServices;
using System.Text;
using GreyHackBrowser.Native;

namespace GreyHackBrowser.Tests.Support;

internal sealed unsafe class BridgeSession : IDisposable
{
    private readonly string folder;

    public List<BridgeEventRecord> Events { get; } = [];

    static BridgeSession()
    {
        NativeLibrary.SetDllImportResolver(typeof(BridgeSession).Assembly, ResolveBridge);
    }

    public BridgeSession()
    {
        string sdk = Environment.GetEnvironmentVariable("ULTRALIGHT_SDK") ?? "";

        Assert.SkipWhen(sdk.Length == 0, "ULTRALIGHT_SDK names no extracted Ultralight SDK");
        folder = Path.Combine(
            Path.GetTempPath(),
            $"greyhack-browser-tests-{Environment.ProcessId}"
        );

        if (Directory.Exists(folder))
            Directory.Delete(folder, true);

        Directory.CreateDirectory(folder);

        // Copies, as the renderer's sandbox doesn't follow symbolic links out of the plugin folder.
        foreach (string file in Directory.GetFiles(Path.Combine(sdk, "bin")))
            File.Copy(file, Path.Combine(folder, Path.GetFileName(file)));

        CopyFolder(Path.Combine(sdk, "resources"), Path.Combine(folder, "resources"));

        string renderer = $"greyhack-browser-renderer{(OperatingSystem.IsWindows() ? ".exe" : "")}";

        File.Copy(Path.Combine(TargetFolder, renderer), Path.Combine(folder, renderer));

        byte[] path = Encoding.UTF8.GetBytes(folder);
        BrowserStartStatus status;

        fixed (byte* data = path)
            status = NativeMethods.greyhack_browser_start(data, (nuint)path.Length);

        Poll();
        Assert.Equal(BrowserStartStatus.Success, status);
    }

    public uint CreateView(uint width, uint height, string bootstrap)
    {
        byte[] bytes = Encoding.UTF8.GetBytes(bootstrap);
        uint view;

        fixed (byte* data = bytes)
            view = NativeMethods.greyhack_browser_view_create(
                width,
                height,
                data,
                (nuint)bytes.Length
            );

        Assert.NotEqual(0u, view);
        return view;
    }

    public static void Click(uint view, int x, int y)
    {
        NativeMethods.greyhack_browser_view_mouse_event(
            view,
            (uint)BrowserMouseAction.Move,
            x,
            y,
            0
        );
        NativeMethods.greyhack_browser_view_mouse_event(
            view,
            (uint)BrowserMouseAction.Press,
            x,
            y,
            (uint)BrowserMouseButton.Left
        );
        NativeMethods.greyhack_browser_view_mouse_event(
            view,
            (uint)BrowserMouseAction.Release,
            x,
            y,
            (uint)BrowserMouseButton.Left
        );
    }

    public void LoadHtml(uint view, string html)
    {
        byte[] bytes = Encoding.UTF8.GetBytes(html);

        fixed (byte* data = bytes)
            NativeMethods.greyhack_browser_view_load_html(view, data, (nuint)bytes.Length);
    }

    public void EvaluateScript(uint view, string script)
    {
        byte[] bytes = Encoding.UTF8.GetBytes(script);

        fixed (byte* data = bytes)
            NativeMethods.greyhack_browser_view_evaluate_script(view, data, (nuint)bytes.Length);
    }

    public void WaitFor(Func<BridgeEventRecord, bool> predicate)
    {
        var deadline = DateTime.UtcNow.AddSeconds(10);

        while (!Events.Any(predicate))
        {
            Assert.True(DateTime.UtcNow < deadline, "no matching event");
            Thread.Sleep(10);
            Poll();
        }
    }

    public (uint Width, uint Height, byte[] Pixels) WaitForFrame(uint view)
    {
        var deadline = DateTime.UtcNow.AddSeconds(10);
        byte[] pixels = [];
        uint width = 0;
        uint height = 0;

        while (true)
        {
            BrowserFrame frame;
            BrowserFrameStatus status;

            fixed (byte* data = pixels)
                status = NativeMethods.greyhack_browser_view_copy_frame(
                    view,
                    data,
                    width,
                    height,
                    &frame
                );

            if (status == BrowserFrameStatus.NewFrame)
                return (width, height, pixels);

            if (status == BrowserFrameStatus.SizeMismatch)
            {
                (width, height) = (frame.width, frame.height);
                pixels = new byte[width * height * 4];
                continue;
            }

            Assert.Equal(BrowserFrameStatus.NoNewFrame, status);
            Assert.True(DateTime.UtcNow < deadline, "no frame was rendered");
            Thread.Sleep(10);
        }
    }

    public void Dispose()
    {
        NativeMethods.greyhack_browser_stop();

        if (Directory.Exists(folder))
            Directory.Delete(folder, true);
    }

    public void Poll()
    {
        BrowserEvent browserEvent;

        while (NativeMethods.greyhack_browser_next_event(&browserEvent))
        {
            Events.Add(
                new BridgeEventRecord(
                    browserEvent.kind,
                    browserEvent.view,
                    browserEvent.stage,
                    Read(browserEvent.name),
                    Read(browserEvent.argument),
                    Read(browserEvent.message),
                    Read(browserEvent.text),
                    browserEvent.is_trusted
                )
            );
        }
    }

    private static string Read(BrowserText text) =>
        text.length == 0 ? "" : Encoding.UTF8.GetString(text.data, (int)text.length);

    private static string TargetFolder
    {
        get
        {
            string rust = typeof(BridgeSession)
                .Assembly.GetCustomAttributes<AssemblyMetadataAttribute>()
                .Single(attribute => attribute.Key == "GreybelRust")
                .Value!;
            string target =
                Environment.GetEnvironmentVariable("CARGO_TARGET_DIR")
                ?? Path.Combine(rust, "..", "..", "target");

            return Path.Combine(target, "debug");
        }
    }

    private static void CopyFolder(string source, string target)
    {
        Directory.CreateDirectory(target);

        foreach (string file in Directory.GetFiles(source))
            File.Copy(file, Path.Combine(target, Path.GetFileName(file)));

        foreach (string folder in Directory.GetDirectories(source))
            CopyFolder(folder, Path.Combine(target, Path.GetFileName(folder)));
    }

    private static IntPtr ResolveBridge(
        string name,
        Assembly assembly,
        DllImportSearchPath? searchPath
    )
    {
        string file =
            RuntimeInformation.IsOSPlatform(OSPlatform.Windows) ? $"{name}.dll"
            : RuntimeInformation.IsOSPlatform(OSPlatform.OSX) ? $"lib{name}.dylib"
            : $"lib{name}.so";

        return NativeLibrary.Load(Path.Combine(TargetFolder, file));
    }
}
