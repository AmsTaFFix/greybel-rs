# GreyScript programs

A Grey Hack program starts as source compiled in the CodeEditor or through [build](#SHELL_BUILD), then runs from a terminal under a program name with optional arguments. Each source file can contain at most 160,000 characters. Greybel's build tools can prepare source and deploy it to the game; see [Tools](#guide-tools).

## Arguments

`params` is a list containing the program's command-line arguments as strings. [program_path](#GENERAL_PROGRAM_PATH) returns the running program's path, and [current_path](#GENERAL_CURRENT_PATH) returns the current working directory.

```
print program_path.len > 0 // 1
name = "user"
if params.len > 0 then name = params[0]
if name == "--help" then
    print "Usage: myprogram [name]"
    exit
end if
print "Hello, " + name // Hello, user
```

[exit](#GENERAL_EXIT) terminates the program immediately. It accepts an optional message. Convert numeric arguments explicitly with [val](#GENERAL_VAL) and validate them before use.

## Input and timing

[user_input](#GENERAL_USER_INPUT) displays an optional prompt and waits for terminal input. Its options support password entry, single-key input, and history behavior. With `anyKey=1`, the initial key-down completes the call once; a sustained key-down does not repeat it or complete later any-key calls. The final `echo` argument defaults to `1`; pass `0` to hide typed input. Invalid argument types return `user_input: Invalid arguments`.

```
name = user_input("Your name: ")
print "Hello, " + name
```

[wait](#GENERAL_WAIT) pauses execution for the specified number of seconds, or one second when omitted. The duration must be from `0.01` to `300` seconds; anything else is a runtime error. [time](#GENERAL_TIME) returns the seconds since the program started, so the difference of two readings measures an operation.

```
print "starting"
started = time
wait 0.5
print time - started >= 0.5 // 1
```

[poll_input](#GENERAL_POLL_INPUT) returns the key pressed on the terminal without pausing, so a loop can read keys while it draws. If several keys were pressed since the previous call, only the last one is returned; if none was pressed but one is still down, that key is returned. A key that stays down therefore repeats on every keyboard-reading poll until key-up, unlike any-key `user_input`. Like keyboard repeat, only the most recently pressed key repeats: pressing Space while W is down returns Space once, and W is not returned again until it is pressed again, so a program that moves while firing has to remember the movement key itself. A call within 250 ms of the previous call that read the keyboard returns an empty string; a call blocked by this interval does not restart it.

[yield](#GENERAL_YIELD) yields execution until the host's next execution cycle. Use host-provided timing functions rather than busy loops when a delay is required.

## Performance estimates

Greybel's simulated interpreter is much faster than Grey Hack's, and the ratio depends on workload and host. Approximate Grey Hack to simulator time ratios, measured on an Apple-silicon Mac:

| Workload | Grey Hack time / simulator time |
|---|---:|
| Building a string | 31–51× |
| List and map access | 42–46× |
| Drawing one frame of a raycast 3D game (walls, floor and sprites column by column, joined into one string) | 40–45× |
| Drawing one frame of a raycast 3D game into an image of Greybel's terminal extension (rays in GreyScript, walls and sprites as `Image.columns` commands, floors as `Image.blit` rows of images built from string slices) | 13–20× |
| A numeric loop | 110–129× |
| Recursive function calls (`fib`) | 43–59× |

Built-in calls such as `join`, `split` and slicing cost relatively less in Grey Hack than script statements, so a frame whose time goes into script arithmetic and per-call drawing commands rather than string slicing is closer to the other rows. An index truncates a fractional number itself, so `texture[v % height]` with a non-negative `v` needs no `floor` call: in a first-person renderer's floor loop, a texel took 2.2 µs in Grey Hack this way and 5.6 µs with `floor`. Greybel MCP's `performance` estimates Grey Hack time from simulated interpreter work; use `in_game: true` for measurements in Grey Hack.

Programs that draw rich-text frames, one replacing print per frame, measured as Grey Hack's work per terminal update against the simulator's work per frame:

| Rich-text frame workload | Grey Hack work / simulator work |
|---|---:|
| A raycaster building per-column strings with `join` | 29–34× |
| A per-pixel floor loop with string indexing | 29–37× |
| A text interface frame of 120 formatted lines | 16–18× |
| A first-person game drawing 128 × 78 cells, with a look-behind `replace` per printed line | 9–15× |
| A platformer drawing 80 × 54 half-block cells | 8–19× |

In the first-person game the wall loop alone measured 24× and the `replace` 4×, so a frame's factor depends on how much of it goes into built-in calls. The simulator's own time also varies about 2× with the processor core it runs on, which gives the two complete games their lower ends. Treat these rows as a rough range and measure frames in the game.

## Terminal output

The game doesn't send each print to the terminal on its own. Prints collect in a batch, which the terminal is sent every 200 ms the program runs, when the program waits ([wait](#GENERAL_WAIT), [user_input](#GENERAL_USER_INPUT), or a transfer, decipher or scan of the game), and when it ends. A program it launches prints into the same batch.

`print(text, true)` sends the batch so far only if it isn't already replacing, then marks the pending batch as replacing and appends to it. Later prints, replacing or not, append to that same batch until it is sent; the entire batch then replaces everything the terminal shows. Three replacing prints without a wait therefore end with all three on screen. Draw each frame with one print and [wait](#GENERAL_WAIT), or otherwise yield to the next batch, between frames.

Build a replacement frame as one string and print it once when possible. In real Grey Hack, a 200 ms send can fall between the replacing print and later prints that finish the frame, so the frame shows half drawn. Greybel MCP's `performance` output warns when a replacement frame has several prints.

The third argument, `parse_newlines`, defaults to `1` and turns each literal `\n` (backslash followed by `n`) into a line break. Pass `0` to print those characters as written. `print("")` prints an empty line.

```
for step in range(1, 3)
    print("Progress: " + step + "/3", true)
    wait(0.2)
end for
```

[clear_screen](#GENERAL_CLEAR_SCREEN) clears the terminal and drops the batch that wasn't sent yet, so text and terminal extension command lines printed just before it never reach the terminal, and those commands never run; after `greybel.init` it first waits 0.01 seconds when the library printed commands in the last 0.2 seconds. A second call within 0.1 seconds stops the program with "You must wait 0.1 seconds before you can launch clear_screen again".

The terminal has three limits, counted in UTF-16 units (the length of a C# string), tags included:

- A batch contains at most 160,000 characters. When a program prints more between two sends, the game drops the oldest characters of the batch, so the start of the output never shows. Print less per frame or [wait](#GENERAL_WAIT) between large prints.
- A line longer than 256 characters stays intact when its visible text is at most 256 characters and its tags take at most 2,048. Otherwise it is cut into lines of 900 characters when tags make up more than half of it and take at most 2,048, else of 180. The cut can fall inside a tag, which then shows as text.
- `<size>` draws at most 60 pixels; larger sizes draw at 60.

The player's terminal window sets how much of the output shows at once. A new terminal window's text area is about 640 × 358 UI pixels; a maximised one takes 99% of the desktop's width and 92% of its height less the window frame, 1489 × 993 on a 1520 × 1060 desktop, and players can resize windows freely. Simulated MCP reports and screenshots use 1000 × 600 unless `window_width` and `window_height` say otherwise, and the MCP `doctor` tool reports the new, maximised and largest open terminal of the running game. Design a full-screen program for the size players are likely to open, and say which size it needs.

Each printed line is its own block, at least 24 pixels high (the terminal list's item height), so a smaller `<size>` or `<line-height>` doesn't bring separate lines closer together. Rows inside one line do follow `<line-height>`: rows of a line that wraps, and rows joined with `<br>`. For a dense replacement frame, join rows into printed lines with `<br>`, separate printed lines with `char(10)`, and print the resulting string once with replacement. Choose the rows per printed line so their drawn height reaches 24 pixels, or Grey Hack shows a gap below the content: the glyphs of the first row count with their full height and each further row adds its line-height, while an empty last row adds nothing; a `<mark>` counts down to its row's descender, so half blocks with a marked lower half fill their row. Rows times line-height of at least 24 pixels always suffices. `report: "summary"` gives the row count that closes the gap, counting the line's current rows; `ignore_overlaps: true` omits that hint for lines whose rows use negative `<line-height>`, so zero-height overlays do not get a fill suggestion. Each printed line has its own 256-visible-character and 2,048-tag-character limits, and the complete frame must fit the 160,000-character batch.

```
rows = ["#####", "#...#", "#...#", "#####", "#...#", "#...#", "#...#", "#####"]
lines = []
for first in range(0, rows.len - 1, 4)
    lines.push("<size=7><line-height=6px>" + rows[first:first + 4].join("<br>"))
end for
print(lines.join(char(10)), true)
```

Four 6-pixel rows fill each 24-pixel printed line in this example. Check that each encoded group stays within both per-line character limits.

[print](#GENERAL_PRINT), [exit](#GENERAL_EXIT) and the prompt of [user_input](#GENERAL_USER_INPUT) accept TextMesh Pro rich-text tags. Unknown or malformed tags show as text, and Greybel MCP reports them.

### Rich-text tags

The terminal supports these TextMesh Pro color and layout tags. Values in `px` are pixels; `em` values scale with the current font size.

| Tag | Behavior in the terminal | Example |
|---|---|---|
| `<color>` | Text color accepts a color name or 3-, 4-, 6- and 8-digit hex. The shorthand `<#f00>` is a text color too. | `<color=#f00>red</color>` |
| `<size>` | Changes glyph size in pixels, percent or em. `+` and `-` pixel values adjust the base size. Grey Hack caps the result at 60 px, but every printed line remains at least 24 px tall. | `<size=80%>small</size>` |
| `<cspace>` | Adds horizontal advance after every character. Negative pixel values tighten a grid without changing its font size. | `<cspace=-0.9px>███</cspace>` |
| `<line-height>` | Sets spacing between rows made by `<br>` or wrapping inside one printed line. Pixel, em and percentage values work, including zero and negative values. `<line-height=0>` before `<br>` starts the next row on the same baseline, so it draws over the previous row; place it with `<pos>`, as in `<line-height=0>first<br><pos=300px>second`. Negative values move later rows upward, but vertical placement still uses the last row's descender rather than the lowest glyph bound. It cannot remove the 24 px minimum between separate printed lines. | `<line-height=6px>a<br>b</line-height>` |
| `<voffset>` | Moves glyphs vertically from their baseline in pixels or em. Positive offsets raise glyphs; negative offsets lower them. Raising the first row or lowering the last row can make the printed line taller, which can scroll later content out of the window. Raising a later row or lowering an earlier row does not add height. | `<voffset=6px>higher</voffset>` |
| `<scale>` | Stretches each glyph horizontally by the factor around its own center and multiplies its advance; height and line height are unchanged. Because the stretch is centered, a scaled run starts (factor − 1) ÷ 2 glyph widths left of the pen, drawing over the previous character, and creates the same gap before the next one; add `<space>` of that width before and after the run to maintain grid alignment. The center is that of the glyph's own outline, not of its advance: `█` fills its advance, but `▌` and `▐` cover only one half, so with the same factor they land at different offsets from `█`. A `<mark>` under `<scale>` follows the stretched glyph outlines. Check such grids with a zoomed `screenshot` (`region` and `scale`). | `XY<scale=2>██</scale>Z` |
| `<pos>` | Moves the pen to an absolute x position from the text area's left edge, in pixels, em or percent. It ignores `<indent>`, so add the indent to the value to place text relative to it. It does not start a new row, so text can overlap. | `left<pos=50%>right` |
| `<indent>` | Moves the pen to the indent and starts every later row of the printed line there, after `<br>` or wrapping, until `</indent>`. | `<indent=200px>first<br>second` |
| `<mark>` | Draws a highlight over primary-font text. Use only 6- or 8-digit hex colors (`#RRGGBB` or `#RRGGBBAA`); shorter forms such as `<mark=#f00>` draw white, unlike short text colors. | `<mark=#00ff0080>marked</mark>` |

Scaled `█` grids can show hairline seams where adjacent glyph edges meet. This is rasterization of abutting edges, not a narrower glyph metric.

For a block grid, start with a `<cspace>` pixel value of `-0.5 × scale`, then check a zoomed screenshot and adjust it. Negative spacing also reduces the advance, so account for following text and borders.

The game adds its terminal line-spacing setting to every explicit `<line-height>`: `4.5 × 0.01 × the terminal component's font size`. At the default component size of 16.5 px this adds 0.7425 px to the spacing between row baselines. `<size>` and `<scale>` tags do not change that component-level addition, so, for example, size 9.5 with `<scale=1.40>` and `<line-height=12px>` places row baselines 12.7425 px apart. `report: "geometry"` may show this as 12.74 after rounding.

Each printed line is bottom-aligned using the last row's descender. Negative `<line-height>` values move later rows up relative to earlier rows, but also shrink the line's computed vertical extent. The 24 px minimum then shifts every row down within the printed line's block; a sufficiently large negative extent can push even the first row below the block. Use a fixed row count and line-heights for an overlay rather than adding a negative-height row to an existing layout.

TMP draws all marks of a printed line after all its primary-font glyphs, so an opaque `<mark>` color hides every letter under it, including letters placed over it later with `<pos>`; use a translucent color to show both. A highlight spans from the first to the last character of the marked run, space characters and `<space>` gaps between them included; spaces at the end of a printed line are not part of it, so `<mark=#ff0000>ab   </mark>` at a line end highlights only `ab`; `<space>` and `<pos>` gaps before the first character or after the last aren't covered, so start and end a band with a character, such as a transparent dot: `<mark=#777777><alpha=#00>.<space=200px>.<alpha=#ff></mark>`. A highlight is as tall as the primary font's row metric at the current `<size>`, `1.2574s` from descender to ascender, whatever the `<line-height>`: rows of `<br>` closer than that overlap their marks, and rows further apart have a dark seam between them. To fill rows of `<line-height=h>`, use a size of at least `h ÷ 1.2574`, such as `<size=9.54>` for `<line-height=12px>`; at `<size=8.8>` a seam about a pixel high remains. Check it with a zoomed `screenshot`. Marked runs containing only `<space>` or `<mspace>` tags have no glyphs and draw no highlight. Grey Hack also draws no mark for a whitespace-only run moved backwards with `<pos>`, as in `<#f00>UNDER<pos=0px><mark=#777777>          </mark>`; put the marked spaces before the text or draw the highlight with block glyphs instead.

A positive `<voffset>` on the first row adds height above the line when it raises the ascender; a negative offset on the last row adds height below the line when it lowers the descender. For example, `<size=8><line-height=8px><voffset=12px>up</voffset><br>base` is taller than 24 px, while `<size=8><line-height=8px>base<br><voffset=12px>up` stays at 24 px. Likewise, `<size=8><line-height=8px><voffset=-12px>down</voffset><br>base` stays at 24 px, while `<size=8><line-height=8px>base<br><voffset=-12px>down` is taller.

For a downward overlay, lower an earlier row and use an unoffset last row to set the bottom. Closing the offset and ending that printed line with a zero-line-height row, such as `</voffset><line-height=0px><br><size=1> `, can prevent a small downward excess from scrolling the window; the tag must precede `<br>` so it controls the row break. For an upward overlay, put the raised glyphs in a later row so the first row sets the top. A larger `<size>` still contributes its own font metrics. Check the result with Greybel MCP's `report: "geometry"`, which gives each line's viewport top, drawn height and row count, plus each row's top, baseline and the drawn bounds of its glyphs and marks, and reports excess height and window overflow.

Block glyphs such as `█`, `▀` and `▄` come from a fallback font. At font size `s`, `█` advances `0.6001s` and draws `1.3999s` high, about 111.3% of the primary font's `1.2574s` row metric before line spacing. Its bounds extend `0.0149s` above the primary ascender and `0.1261s` below the primary descender. Within one printed line block glyphs draw over primary-font letters regardless of tag order, and `<mark>` does not tint them. Overlapping glyphs of different terminal lines stack unpredictably in Grey Hack: its terminal list draws lines in the order it created or reused their views, so the lines of one print usually put the earlier line on top, and with replacing prints the order alternates between frames, so overlapping lines flicker in the game while a simulator screenshot, a single frame, looks stable. Overlapping printed lines (negative `<line-height>` or `<voffset>`) therefore can't add rows; inside one printed line, `<br>` rows can. Don't draw text over another line's glyphs; replace the cells under HUD text with the text itself. A report notes such overlaps as `glyphs over line N`.

Fullwidth forms such as `ＡＢＣ　１２３`, CJK punctuation and common hanzi use Grey Hack's first Noto Sans Mono CJK fallback, which the simulator includes. Rarer hanzi from the game's ten later CJK atlases still show `?` in the simulator; MCP terminal diagnostics name each such character and its lines. A character absent from all of Grey Hack's fonts shows `?` in both and has no font diagnostic.

The terminal also supports `<b>`, `<i>`, `<u>`, `<s>`, `<sub>`, `<sup>`, `<font-weight>`, `<smallcaps>`, `<lowercase>`, `<uppercase>`, `<alpha>`, `<font>`, `<material>`, `<rotate>`, `<space>`, `<mspace>`, `<br>`, `<nobr>`, `<align>`, `<width>`, `<line-indent>`, `<margin>`, `<sprite>` and `<noparse>`, with their TextMesh Pro meanings.

The terminal list starts its first line 10 px below the window's top and reserves 10 px below its last line, and lines at the minimum height start 24.01 px apart, so a window `H` pixels high shows `floor((H − 20) / 24.01)` minimum-height line blocks; taller lines take their own height plus 0.01 px. A normal newline-ending `print` adds an extra empty line after the final content line. For example, a 600 px window can show 24 line blocks at the 24 px minimum, but only 23 contain printed content; one more line scrolls the first out of view. `report: "geometry"` lists each line's top.

[format_columns](#GENERAL_FORMAT_COLUMNS) aligns text in columns by its characters, so tags inside would break the alignment: format the plain text first and add the tags afterwards.

```
table = format_columns("NAME SCORE" + char(10) + "ada 42")
print "<b>" + table + "</b>"
```

## Launching programs

[launch](#SHELL_LAUNCH) runs another program and waits until it ends. It returns `1` once the program started, whether it then completes or fails, and `0` or an error message when it could not start, for example when its file is missing or isn't executable. On a remote shell, the program starts in that shell user's home folder. A program launched at more than 32 levels of nesting is interrupted with "Program interrupted. Too many stack calls."

A launched program sees its own path as [program_path](#GENERAL_PROGRAM_PATH) and the path of the program that launched it as [launch_path](#GENERAL_LAUNCH_PATH); a program started from the terminal sees its own path in both. Values pass between them through [get_custom_object](#GENERAL_GET_CUSTOM_OBJECT), a map shared by a program and every program it launches. [Errors and pitfalls](#guide-errors) shows how to use this to run code that may fail.

## Imports

[import_code](#GENERAL_IMPORT_CODE) incorporates another source file when the program is compiled. It allows a program to span files while respecting the 160,000-character limit for each source file.

```
import_code("lib/tools.src")
print shout("hello") // HELLO
```

For this example, `lib/tools.src` defines `shout` as a function returning `text.upper`.

In Grey Hack, `import_code` inserts the file's text where the call stands before the program compiles, so the file's code runs there: at the top level, its names are globals; inside a function, its names are locals of the function and the code runs at each call. The same file twice in one file is the error `<path> already imported.` In Grey Hack, the import path is absolute and an imported file cannot import another file. The game finds `import_code(` anywhere in a file's text when it compiles, including in comments and strings: `// import_code("/lib/old.src")` still imports the file. Only an `import_code` written directly after `//`, as in `//import_code("/lib/old.src")`, is skipped. Greybel ignores both; its language server warns about each `import_code(` the game would still import. Greybel additionally resolves a relative path from the importing file, and an absolute path from the project folder: the folder of `greybel.json`; without one, the workspace folder in VS Code, or else the entry file's folder. During a build, Greybel rewrites paths for the files' in-game locations and writes every `import_code` into the entry file.

Greybel's build, run and type analyzer treat `import_code` as adding the file's code to the main program once, like [#include_once](#guide-greybel):

- In the entry and the files it includes, a file runs at its first `import_code`; later directives do nothing. If that first directive is inside a function or block, it stays there and runs each time the function or block runs, as in the game. The type analyzer warns about an `import_code` in a function or block (`import-code-in-block`).
- A file that a module (`#import`) loads runs at program start, before the entry's first statement, so its names are globals that the modules and the entry share.
- A nested file loaded with `import_code` runs immediately before the file that loads it; place such an `import_code` at the start of its file (`misplaced-import-code`).

In a runtime error of a program built with imports, an imported line is named by its file's name and its line in that file, as in `[lib.src line 2]`, and a line of the program's own file by its line alone, as in `[line 3]`.

Unlike Greybel's `#import`, `import_code` does not return a `module.exports` object. Imported definitions become available in the importing program's code. See [Greybel modules](#guide-greybel) for the build-time alternative.

## Game access

[get_shell](#GENERAL_GET_SHELL) returns the shell in which the program runs, or another accessible shell when credentials are supplied. The shell's [host_computer](#SHELL_HOST_COMPUTER) exposes files, processes, users, and networking operations. Use [typeof](#GENERAL_TYPEOF) to identify game objects and [isa](#guide-type-conversion) for language-level type checks.

```
shell = get_shell
computer = shell.host_computer
print typeof(computer) // computer
home = computer.File("/home")
print home.path        // /home
```

Game objects compare and hash by identity. Requesting the same underlying shell, computer, file, router, port, or library again returns the same object.

File operations require execute permission on every parent folder, not only access to the final file or folder. Changing directory with [cd](#GENERAL_CD) requires execute permission on the target folder as well. Partial recursive copies and deletions can return warnings instead of succeeding silently.

## MetaMail

[mail_login](#GENERAL_MAIL_LOGIN) returns a [MetaMail](#METAMAIL) account object. [read](#METAMAIL_READ) and [delete](#METAMAIL_DELETE) take lists of mail ID strings; `read` returns one content string per ID, while `delete` removes every match. [delete_all](#METAMAIL_DELETE_ALL) removes the entire account's mail. Fetching, reading, and deleting refresh the account first.

Every MetaMail method shares a two-second cooldown after the previous mail operation. Calling again sooner returns `MetaMail: Wait 2 seconds before using mail again.` Sending uses the account represented by the object as the sender.

The mail account of an NPC works like any other account, and its mailbox is filled the first time the account is used. Once an NPC is fired or has died, [mail_login](#GENERAL_MAIL_LOGIN) returns `This account is disabled.` In Grey Hack this can lag: the game checks a copy of the NPC's state that it stores with the NPC's workstation, and that copy is updated only when the workstation is next accessed, for example by connecting to it. Until then a fired or dead NPC's account may still accept logins. Greybel reads the NPC's current state, so it refuses the login at once.

The API reference documents each object's methods, properties, return types, and possible error strings. Check permissions and return values instead of assuming that every operation succeeds.
