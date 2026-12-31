# greyhack-browser-bridge

The native side of the [browser plugin](../../dotnet/greyhack-browser/README.md), which renders HTML with
[Ultralight](https://ultralig.ht) 2.0 for C#. It has two parts:

- **The bridge**, the library the plugin calls (`greyhack_browser_bridge.dll`, `libgreyhack_browser_bridge.so` or
  `.dylib`). It starts the renderer, sends it the plugin's views, pages and input, and stores the events and frames the
  renderer reports for the game's main thread. Nothing of Ultralight runs in the game's process.
- **The renderer**, `greyhack-browser-renderer`, a process in the plugin folder that runs Ultralight inside the
  operating system's sandbox. Bridge and renderer communicate over the
  [`greyhack-browser`](../../../protocols/browser/model.protocol) protocol on the renderer's standard input and output.

Pages come from other players and run JavaScript, so the bridge and the renderer restrict what a page can do:

- **Loading:** the renderer loads Ultralight's libraries at run time from the plugin folder (`libloading`), never
  linked: the crate builds and its unit tests run without the SDK.
- **Rendering:** the renderer's main thread owns every Ultralight object, handles the bridge's messages and renders at
  60 frames per second while views exist. Changed frames are sent in Unity's layout (BGRA, bottom row first), and the
  plugin copies the newest frame of a view straight into its texture's memory.
- **Events:** load stages, console messages, cursor changes, logs, commands and clipboard writes are queued and read by
  the game's main thread with `greyhack_browser_next_event`; no callbacks cross into C#.
- **Stopping:** `greyhack_browser_stop` closes the connection and kills the renderer if it doesn't exit within two
  seconds, as a page's script can block it. The renderer also exits when the game does. If the renderer exits by
  itself, the bridge reports an `Exit` event, and the next start replaces it.

## Commands and the clipboard

- **Commands:** a view is created with a bootstrap, a function expression that runs before any of the page's scripts on
  each load and receives `send(name, argument)`. The function is no property of any of the page's objects, so page
  scripts have no reference to it. Each command reports whether it was sent while the renderer dispatched the bridge's
  mouse or keyboard input (`is_trusted`). The plugin still checks every command itself (see its README), since a
  page can influence what the bootstrap sends.
- **Copying:** a Copy or Cut shortcut carries a one-time operation identifier. A page copy during that key becomes a
  `Clipboard` event with its view and operation; C# accepts one matching event within half a second. Copies during
  clicks, other keys or outside input are discarded.
- **Pasting:** a page reads only the text the plugin passes with a key event, which it does for the paste shortcut.

## Sandbox

The renderer can read the plugin folder and the system's libraries, configuration and fonts, write only Ultralight's
cache folder, and has no network, no new processes and no files the game passed on. On Unix the cache must be a real
directory owned by the user, with mode 700; symlinks and other file types are refused. The renderer receives only the
environment variables it needs for paths, locales, fonts and system folders.

| Platform | Mechanism |
|---|---|
| macOS | A Seatbelt profile (`sandbox_init`) that denies everything not allowed, including every network operation and starting programs. |
| Linux | Landlock restricts files; startup fails if the kernel cannot enforce it. A seccomp filter fails `socket`, `io_uring`, `execve`, `ptrace`, cross-process memory calls and cross-process signals. |
| Windows | The bridge starts the renderer in an AppContainer without capabilities, so without network, with read access to the plugin folder, in a job object that allows no further processes and ends it with the game. The renderer refuses to run outside an AppContainer. |

`tests/sandbox.rs` runs a sandboxed process that tries each of these on macOS and Linux. The Windows AppContainer code
has only been compiled, not run.

## Blocked network requests

The free Ultralight edition never calls its network-request callback, so besides the sandbox the renderer blocks
requests in Ultralight itself:

- Every page starts with a `Content-Security-Policy` that allows only local `file:`, `data:` and `blob:` content, no
  connections, frames, forms or base URLs, no `eval`, `new Function` or WebAssembly, and fonts and media only from
  files; DNS prefetching is off. A page can add policies but not relax or remove this one.
- A main-frame navigation to anything but `file:`, `about:`, `data:` or `blob:` is stopped.
- Ultralight's file system serves only its `resources/` and the `.imgsrc` files of registered images, so a page can't
  load another page without the policy.
- New windows and downloads are refused, and views use a session that stores nothing on disk.

`tests/ultralight.rs` makes 35 kinds of requests from pages against a local server and checks that none arrives.

## C# bindings

`src/exports/` is the C ABI. `tests/cs.rs` generates the plugin's
[`NativeMethods.g.cs`](../../dotnet/greyhack-browser/src/native/NativeMethods.g.cs) from it with csbindgen; set
`UPDATE_CS=1` to regenerate it.

## Tests

From `greybel/rs`:

```sh
cargo nextest run -p greyhack-browser-bridge
# With Ultralight: .github/scripts/download-ultralight.sh extracts the pinned SDK.
../../.github/scripts/download-ultralight.sh macos-arm64 /tmp/ultralight
ULTRALIGHT_SDK=/tmp/ultralight cargo nextest run -p greyhack-browser-bridge --features ultralight
```

The tests build a plugin folder from hard links or copies: the sandbox doesn't follow symbolic links out of it.
