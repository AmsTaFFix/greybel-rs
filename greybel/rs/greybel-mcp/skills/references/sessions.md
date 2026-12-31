# Interactive sessions

The session tools need the `session` toolset: a server started with `greybel mcp --tools all`, or with `run,session` in its `--tools` list (Toolsets in the Greybel MCP basics).

A session is a program that continues running between tool calls, so input can be given when the program requests it instead of all at once. `run` and `run_tests` accept their `input` and `keys` in advance; use a session when the input depends on what the program printed, when the user should respond, or to explore step by step.

## Starting

`session_start` takes `code`, `path` or `project` like `run`, plus `kind`:

- `run` (default): the program runs; a `user_input` request waits for session_input. `session_pause` freezes it for a precise `session_screen`, and `session_continue` resumes it. Statement steps require `debug`.
- `debug`: also stops at `breakpoints` and `debugger` statements, and can be paused and stepped. Each stop shows its location, the call stack, the local variables and the `watch` values; `locals: false` omits the locals. A `run` session paused with session_pause shows its location, calls and `watch` values without the locals unless `locals: true`; session_evaluate reads any variable.
- `repl`: runs the code (or nothing) to its end and stops there; `session_evaluate` then runs more code in that state. A final expression returns its value (`Value: 42 (number)`), statements return what they printed, and variables and functions stay for later evaluations.

```json
{ "kind": "repl", "code": "router = get_router(\"12.12.12.12\")" }
```

`in_game: true` runs the session in the player's Grey Hack single-player save instead of the simulated world; it needs a server started with `greybel mcp --allow-game`. `input` and `keys` given here are read first, before the session waits for more; in the game, `keys` and `session_input` keys reach the program as a player's keys would: after `greybel.init` several keys can be down at once, as in the simulator; without it one key is down at a time, so a key pressed while another is down releases it, and the released key isn't pressed again.

## The state

Replies start with the session's state and include `Printed:` when there is new output since the previous reply:

- `Session 1 is running.`: it is still working; `session_wait` lets it run longer.
- `Session 1 waits for a line of input after the prompt "Name:"`: respond with `session_input` and `line`. Hidden input, such as a password, says so.
- `Session 1 waits for a key press`: respond with `session_input` and `key`, a character such as `w`, a space as `" "` or `Space`, or a name such as `Enter`.
- `Session 1 is stopped at main.src:12:3 (breakpoint).` with calls, locals and watch values; `Session 1 is ready` for a `repl` session.
- `Session 1 has ended.` with how and the full terminal; the session no longer exists.

Calls that accept `wait_seconds` let the program run for that duration (default 3, at most 120), and return earlier when it stops, waits for input or ends. `session_start`, `session_input`, `session_wait`, `session_end`, `session_pause`, `session_continue` and `session_step` accept `terminal` as `run` does: `"auto"` (default), `"full"`, `"text"` or `"none"`; `none` omits both new output and the final terminal without changing the session. With `wait_seconds: 0`, `session_pause` can say the pause was requested but the program has not stopped yet; use `session_wait` to reach the stop.

## Giving input

- `session_input` with `line` responds to a waiting `user_input`; with `key` an any-key `user_input` or the next `poll_input`. Input given while the program doesn't wait is read by its next read or poll; a key sent before the `keys_from` start is pressed when it comes.
- `session_window_event` acts in the program's script window now, with one `event` as in `run`'s `window_events` without `at_seconds`, `at_wait` and `window`, such as `{"click": "ok"}`; the reply says whether the window performed or refused it. `session_start` also takes `window_events` and `window_events_from`. `session_window` returns the windows as they are, with the page's and the program's events and an image of the last window shown, without letting the program run.
- When the input should come from the user and you don't know it, request it from the user, then send their response. Never guess passwords or other secrets.
- `prompt_user: true` on session_start makes the server request input from the user through the client's input dialog (MCP elicitation), so the program's prompt goes straight to the user. Clients without that dialog get the prompt back as usual, with a note saying so; if the user declines, the program continues to wait.

## Several programs together

Sessions of one seed run in one world, so a server and its client in two sessions see each other's files and services. Give them a `group` to handle them together:

- `session_start` with `group: "net"` for each program; `project` with `all_entries: true` starts every entry of a project in one group, named after the project folder.
- `session_wait` with `group` returns when one of them stops, waits for input or ends, with every member's state and new output. With `until_output`, it waits until one of them prints that text since its previous reply, or ends, such as "listening" from a server that is ready, so the next program starts at the right moment.
- `session_list` shows every session with its kind, group, program and state; `session_pause` and `session_end` take `group` as well.

```json
{ "group": "net", "until_output": "listening", "wait_seconds": 10 }
```

## Debugging

- `session_pause` stops a running `run` or `debug` session wherever it is, for example to capture a game frame or inspect an endless loop. `session_continue` resumes it.
- `session_step` with `step` `over` (default), `into` or `out` advances a stopped `debug` session to the next statement; `session_continue` runs on until the next stop.
- `session_evaluate` runs code where the program is stopped and can change its variables. Its `input` supplies lines to `user_input` in that code; `timeout_seconds` limits the evaluation (default 10, at most 120).
- `session_breakpoints` replaces the breakpoints; an empty list removes them.

## Looking and ending

- `session_screen` returns the terminal as it is, with `report`, `screenshot` and `screenshot_path` as for `run`, and with `frames` the frames since the previous `session_screen` with `frames`. `terminal: "none"` omits the terminal text when only those other results are wanted. `frames.at_seconds` selects the frame on screen at each absolute time since the program started, and combines with `separate`. `frames.folder` saves each selected frame as a PNG named with its number and time. As for `run`, `images: "saved"` omits inline screenshot and frame images while `screenshot_path` and `frames.folder` save them and the text lists their paths. To watch a game: `session_input` keys, then `session_screen` with `frames`. In-game images and frame timing come from Grey Hack by default; the result names a simulator fallback and its reason.
- `stream: true` on `session_start` streams the terminal live until the session ends and the reply gives the address: a page at `/` for a browser, Motion JPEG at `/stream.mjpeg` (browsers, VLC, OBS), YUV4MPEG2 at `/stream.y4m` (VLC; `ffmpeg -i http://127.0.0.1:PORT/stream.y4m game.mp4` records it in any format) and the latest frame at `/frame.png`. `stream_port` picks the port instead of a free one and also starts a stream; with multiple entries, each session needs its own free port. An in-game stream uses frames drawn by Grey Hack when available. The stream is for people; you see frames through `session_screen`.
- `session_end` terminates the program and returns its terminal. End sessions you no longer need: at most 8 run at once, and a session no call reaches for 10 minutes ends by itself.
