# Script windows

Since Grey Hack 0.9.7442, a program can open a window of its own on the player's desktop, with labels, buttons, input fields, checkboxes, dropdowns, lists and progress bars, and react to what the player does in it. [create_window](#GENERAL_CREATE_WINDOW) opens the [window](#WINDOW), its `add_` methods add [widgets](#WIDGET) and [containers](#CONTAINER), and [wait_event](#WINDOW_WAIT_EVENT) or [poll_event](#WINDOW_POLL_EVENT) return what the player did. This chapter explains how these parts work together, the rules the game enforces, and where Greybel shows the window. The API reference documents each method with its error strings.

## Windows and widgets

`create_window(title, width, height)` returns a window, 400 × 300 by default. The width is clamped to 200–1600 and the height to 120–1000. The window stays invisible until the program calls [show](#WINDOW_SHOW).

Each `add_` method adds a widget below the previous one and returns it. Its first argument is the widget's id: a name, unique in the window, that events use to tell the widgets apart.

| Method                             | Adds                                                                       | Its value                         | Sends                          |
| ---------------------------------- | -------------------------------------------------------------------------- | --------------------------------- | ------------------------------ |
| `add_label(id, text)`              | A line of text                                                             | none                              | nothing                        |
| `add_button(id, text)`             | A button                                                                   | none                              | `click`                        |
| `add_input(id, value, isPassword)` | A single-line field; a non-zero `isPassword` masks what is typed           | the text                          | `submit` when Enter is pressed |
| `add_textarea(id, value, rows)`    | A multi-line field, `rows` lines high                                      | the text                          | nothing                        |
| `add_checkbox(id, text, value)`    | A checkbox                                                                 | `0` or `1`                        | `change`                       |
| `add_dropdown(id, items, value)`   | A dropdown of the strings in `items`                                       | the selected index                | `change`                       |
| `add_list(id, items, value, rows)` | A list of the strings in `items`, `rows` lines high                        | the selected index, `-1` for none | `change`                       |
| `add_progress(id, value)`          | A progress bar, filled from `0` to `1`                                     | the fill                          | nothing                        |
| `add_row(id)`                      | A [container](#CONTAINER) that places the widgets added to it side by side | none                              | nothing                        |
| `add_column(id)`                   | A container that stacks the widgets added to it                            | none                              | nothing                        |

Rows and columns have the same `add_` methods as the window, so they nest. `rows` is clamped to 3–20, 5 by default. A list selects nothing by default, a dropdown its first item.

A program changes its widgets with these methods; each applies only to the kinds of widget named:

- [set_text](#WIDGET_SET_TEXT): the text of a label, button or checkbox.
- [set_value](#WIDGET_SET_VALUE): the value of a field, checkbox, dropdown, list or progress bar.
- [set_items](#WIDGET_SET_ITEMS): the items of a dropdown or list. It resets the selection: a dropdown selects its first item and a list none.
- [set_enabled](#WIDGET_SET_ENABLED): enables or disables a button, field, checkbox, dropdown or list.
- [set_visible](#WIDGET_SET_VISIBLE): shows or hides a widget or container; hiding a container hides what is inside it.
- [set_color](#WIDGET_SET_COLOR): the color of a button, progress bar, row or column, written as `"#RRGGBB"`. A colored row or column gets a background.
- [get_value](#WIDGET_GET_VALUE): the widget's value.
- [remove](#WIDGET_REMOVE): removes a widget, or a container with everything inside it. Its id can then be used again.

A method used on a widget it doesn't apply to raises a runtime error, such as `set_text: widget has no text` on an input field. After a widget is removed or its window closes, its methods return `null`, even when a new widget has the same id. A program's own changes never send events.

`typeof` returns `"window"`, `"container"` or `"widget"` for these objects.

## Events

[wait_event](#WINDOW_WAIT_EVENT) pauses the program until the player acts in the window and returns the event. [poll_event](#WINDOW_POLL_EVENT) returns the next event at once, or `null` when there is none, so a loop can do other work between events (see the polling loop under [Examples](#guide-script-windows-examples)).

An event is a map:

- `type`: `"click"`, `"submit"`, `"change"` or `"close"`.
- `id`: the id of the widget that sent it, or `null` for `close`.
- `values`: a map from the id of every input field, text area, checkbox, dropdown and list in the window, hidden and disabled ones included, to its value as the event found it. Labels, buttons, progress bars and containers have no entry.

Typing sends no event: the program learns what the player typed from the `values` of the next event, such as the `click` of an OK button. `get_value` also returns the value of the last event the program took, or the last value the program set; it doesn't follow the player's typing.

A `close` event means the player closed the window, which is then closed: its methods and those of its widgets return `null`, and `wait_event` and `poll_event` return `null` too.

## Rules

### Show the window first

Only a shown window receives events. Call [show](#WINDOW_SHOW) once the widgets are added: `wait_event` on a window that was never shown waits until the program is stopped, and `poll_event` never returns an event.

### One window at a time

A program has one window at a time, shared with the programs it launches. `create_window` while a window is open, shown or not, raises `create_window: a window is already open`, also in a launched program whose launcher has a window open. A launched program that receives the window, for example through [get_custom_object](#GENERAL_GET_CUSTOM_OBJECT), can use it.

### Limits

A window has these limits:

- 64 widgets, rows and columns included;
- 32 input fields, text areas, checkboxes, dropdowns and lists;
- 8192 characters of input: each input field reserves 256 and each text area 2000, so four text areas use the full capacity and no input field can be added;
- 12,000 characters of text in labels, buttons, checkboxes and the items of dropdowns and lists;
- 400 list items, over all its lists.

An id has at most 32 characters, a title 64, a text 4000 and an item 64; a dropdown or list contains at most 100 items. An input field's value has at most 256 characters and no line breaks, a text area's 2000. Lengths count UTF-16 units, as Grey Hack's terminal does. Going over a limit raises a runtime error that names it, such as `add_input: too many inputs in the window`; a wrong argument type returns a string such as `"add_label: Invalid arguments"` instead.

### Pacing

- **Windows:** a `create_window` less than one second after the previous one pauses the program until a second has passed.
- **Widgets:** adding more than 64 widgets within one second pauses the program until that second has passed.
- **Changes:** a program's changes to its window reach the screen with its printed output: every 0.2 seconds while it runs, and when it waits, for example in `wait`, `user_input` or `wait_event`. Grey Hack sends them at most once every 0.2 seconds; a program that changes its window and then waits a shorter time pauses until 0.2 seconds have passed since its previous changes, and its prints wait with it.
- **Events:** the window sends at most one event every 0.2 seconds. An event equal to the last one still waiting to be sent, the same type from the same widget, is dropped, so a quick double click can arrive as one `click`. At most 16 events wait for the program; later ones are dropped.
- **Polling:** `poll_event` polls the game for a new event at most once every 0.1 seconds; calls in between return `null`.

### Which widget sends which event

Buttons send `click`. Input fields send `submit` when the player presses Enter in them; text areas send nothing, and Enter starts a new line in them. Checkboxes send `change` when they are toggled, dropdowns when an item is picked, and lists when an item is selected. Labels, progress bars, rows and columns send nothing. A disabled or hidden widget, or one inside a hidden container, sends nothing: its events are dropped. The player closing the window sends `close` at once; the events the window hasn't sent yet are dropped.

The player moves between the widgets with Tab and Shift+Tab, and Enter or Space presses the focused button.

### When the window closes

The window closes, and its methods return `null` afterwards, when:

- the program calls [close](#WINDOW_CLOSE);
- the player closes it, which the program receives as a `close` event;
- the program that created it ends, crashes or is stopped. A window that a launched program created closes when that program returns to its launcher, while the launcher's own window stays open.

### SSH encryption

`create_window`, `wait_event` and `poll_event` raise a runtime error in an SSH encryption process; the widget methods don't.

## In Greybel

Greybel's simulator runs script windows as Grey Hack does: the same methods, limits, error messages, pacing and closing rules. Greybel draws the window as Grey Hack draws it with its default theme, and the player's actions follow the game's rules for events, Tab, Enter and Space.

- **VS Code:** the window opens in its own tab when the program calls `show`, in simulated and in-game runs. Closing the tab closes the window and sends `close`; the tab closes with the window and when the run ends. While a debug session is paused, the tab stays open and its events wait for the program.
- **Web editor:** the window floats above the execute panel; drag it by its title bar. Its close button sends `close`.
- **Command line:** `greybel execute` opens the window as a page in the system browser (`--gui browser`, the default when it runs in a terminal), and prints the page's address. `--gui off` prints the window's widgets and values when it is shown and closed instead; the window then takes no events, so `wait_event` waits until Ctrl+C. `--gui-events` plays a list of events as Greybel MCP's `window_events` does, with `--gui off`, and `--window-screenshot` saves the last window as an image. `greybel repl` takes `--gui` too.
- **Greybel MCP:** `run`, `run_tests` and sessions take `window_events`, which act in the window as a player would: type into fields, click, change, submit and close. Their results list each window with its widgets and values, the events, and the actions the window refused, with an image of the window; test cases check it with `expected_window` and `expected_events`.
- **In-game runs:** a program that Greybel runs in Grey Hack shows its window in VS Code, the command line's page or Greybel MCP's results, not on the game's desktop; the game itself takes the events and applies its rules. A player who runs the program in the game sees the game's own window.

Grey Hack's Streaming Mode settings hide part of each address (IP, web, mail and bank addresses) in the texts and items of a window, but not in the values of fields. Simulated runs censor the modes listed in `run.streaming` of `greybel.json`, none by default; in-game runs follow the player's settings.

```json
{
  "run": { "streaming": ["ip", "email"] }
}
```

The API types `window`, `container` and `widget` are reserved names: a class named `window`, `container` or `widget` is reported as the name of an API type. Variables with these names are fine.

## Examples

### A login form

The form waits for the OK button or Enter in one of its fields, and checks the account with [get_shell](#GENERAL_GET_SHELL). A label in a row reports the result, and the program ends when the player closes the window or clicks Cancel.

```
w = create_window("Sign in", 320, 220)
w.add_label("title", "Sign in to this computer")
w.add_input("user")
w.add_input("pass", "", 1)
buttons = w.add_row("buttons")
buttons.add_button("ok", "OK")
buttons.add_button("cancel", "Cancel")
status = w.add_label("status", "")
w.show
while true
    event = w.wait_event
    if event == null or event.type == "close" or event.id == "cancel" then break
    if event.id != "ok" and event.type != "submit" then continue
    if event.values.user == "" then
        status.set_text("Enter a user name.")
        continue
    end if
    shell = get_shell(event.values.user, event.values.pass)
    if shell == null then
        status.set_text("Wrong user or password.")
    else
        print("Signed in as " + event.values.user)
        break
    end if
end while
w.close
```

`w.close` returns `null` when the player already closed the window, which is harmless here.

### A list and a dropdown

The dropdown picks a folder and the list shows its files. `set_items` resets the list's selection, so the Open button stays disabled until the player selects a file.

```
folders = ["/bin", "/usr/bin", "/etc"]
computer = get_shell.host_computer
w = create_window("Files", 360, 320)
folder = w.add_dropdown("folder", folders)
files = w.add_list("files", [], -1, 8)
open = w.add_button("open", "Open")

show_folder = function(path)
    file_names = []
    dir = computer.File(path)
    if dir != null then
        for file in dir.get_files
            file_names.push(file.name)
        end for
    end if
    file_names = file_names[:100]
    files.set_items(file_names)
    open.set_enabled(0)
    return file_names
end function

names = show_folder(folders[0])
w.show
while true
    event = w.wait_event
    if event == null or event.type == "close" then break
    if event.id == "folder" then names = show_folder(folders[event.values.folder])
    if event.id == "files" then open.set_enabled(event.values.files >= 0)
    if event.id == "open" then
        print("Open " + folders[event.values.folder] + "/" + names[event.values.files])
        break
    end if
end while
w.close
```

The values of a dropdown and a list are indexes, so the program stores the folders and names it showed to look them up. A list contains at most 100 items, so the program shows the first 100 names.

### Polling in a loop

A program that works while its window is open reads events with `poll_event` between steps. Here a progress bar advances every 0.2 seconds until it is full or the player clicks Stop.

```
w = create_window("Scan", 300, 150)
bar = w.add_progress("bar")
w.add_button("stop", "Stop")
w.show
for step in range(1, 20)
    event = w.poll_event
    if event != null and (event.type == "close" or event.id == "stop") then break
    bar.set_value(step / 20)
    wait(0.2)
end for
w.close
```

Wait at least 0.1 seconds between calls to `poll_event`, since calls within 0.1 seconds of the game's previous response return `null`, and 0.2 seconds when each step changes the window.
