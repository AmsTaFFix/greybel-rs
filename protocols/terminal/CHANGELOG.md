# terminal

## 2.0 · 2026-12-31

### Major changes

- **Update the message hook too: run `greybel doctor --fix`.**

  Hook 3.0.0 is incompatible with this version.

  Greybel's programs, editors and the message hook use typeport 1.0.1.

  - A running daemon from Greybel 1.0.0 to 1.0.3 is incompatible with this version. The CLI tells you to run `greybel daemon update`, and VS Code shows **Update the daemon**. With `--daemon-auto-update` or `greybel.daemon.autoUpdate`, programs update it when it has no running tasks.
  - Images that Greybel 1.0.0 to 1.0.3 packed into your scripts still draw.
  - A connection to Grey Hack's message hook that stops reading no longer blocks the hook's other connections.
  - When the program on the other end of a connection stops reading, messages waiting to be sent are limited to 16 MiB. New messages then fail instead of using more and more memory.

## 1.1 · 2026-12-18

### Minor changes

- - Formatting a document in the editors retains its comments at their positions, including those inside maps and lists and after `class` and `switch` lines and their `end`, and retains a final line break.
  - The type analyzer resolves `globals[name] = ...` inside `for name in ["a", "b"]` to exactly those names, and a name that only an entry under a computed key can supply gets a `dynamic-reference` note pointing at that write.
  - Inside `if x.hasIndex("k")` or `if hasIndex(x, "k")`, also joined with `and`, reading `x.k` or `x["k"]` no longer reports `Cannot find "k" in this map.`
  - Hovers, completions, signature help, inlay hints, the call hierarchy and code actions cover every program a file belongs to; differing types show `(when run from main.src)`.
  - `globals`, `locals` and `outer` are scope maps whose entries share types, references, completions and rename with variables, including aliases, returned scopes and unions; assignments to `globals` or `locals` are errors, and assigning `outer` warns that reads still use the enclosing scope.
  - Build source maps give block-closing lines such as `end if`, `end for` and `end function` the last line of their block, so `source_position` and game errors on them name a source line.
  - `typeof(x) == "shell"` narrows `x` to that API class, and a custom type's name narrows to the type and its instances; `!=` removes them. A name that is neither, such as a map's `classID`, narrows to maps.
  - `typeof` narrowing uses what `typeof` returns for API objects, such as `"MetaxploitLib"` for `metaxploit`, also in `or` sets with basic types and in `switch typeof(x)`; testing the API type name instead, such as `"metaxploit"`, is an `impossible-typeof` warning, and hovers on API type names and the API reference name what `typeof` returns.
  - A function's local no longer reports shadowing an outer variable that is only ever a `for` loop variable, such as a top-level `for i` in another `import_code` file.
  - The interpreter caches string positions, so indexing, slicing and `len` of long non-ASCII strings no longer scan from the start, and `performance` doesn't overstate such code.
  - Members of strings, lists and numbers that are neither in their API nor added to `string`, `list` or `number` by the program are reported as `unknown-member` warnings with close-name suggestions, such as `"1.5".to_float`.
  - Map indexes and map literal keys resolve single-assignment constant variables and `+` expressions to named entries, including scope-map aliases; dynamic scope writes provide types for otherwise unresolved names, and missing constant keys in closed maps report the same diagnostic as dot access.
  - The outline lists exports, enum members, `type` statements and assignments in `switch`; references and the call hierarchy of an exported function, from `export` or a `module.exports` map, include member accesses in importing files.
  - A created file no longer starts a workspace search: the language server reads the file, or searches a created folder, and registers its file watchers dynamically. Workspace searches are about five times faster.
  - The language server discovers nested `greybel.json` projects and uses each file's nearest manifest for imports, parsing, exclusions, diagnostics and formatting; manifest changes reload affected documents.
  - The terminal works without WebGL2: software painting with `text-mesh-raster` (terminal 1.1 `Paint`).
  - Output printed before `wait` or `print(text, true)` shows until the next `clear_screen`, as in Grey Hack: the CLI, the editors and terminal streams no longer skip it, and a replaced line no longer shows an empty terminal first.
  - Simulated terminal images match Grey Hack's terminal: text is drawn as sharp and bright as the game's distance-field shader, and lines wrap within the list's viewport, 10 px narrower for the scrollbar.
  - Simulated terminals draw fullwidth forms, CJK punctuation and common hanzi from Grey Hack's first Noto Sans Mono CJK atlas; terminal reports name characters that need the ten rarer CJK atlases, which remain `?`.
  - Web editor: builds projects with ZIP download, opens and saves folders (Chromium), and allows language-server requests 30 s.
  - Web editor: new and renamed files must be scripts (`.src`, `.gs`, `.ms`), `greybel.json` or `.env` files.
  - Web editor: Clear workspace restores the starter project, clears breakpoints and watches, unlinks folders without changing disk files, and removes share-link parameters.
  - Web editor: codicon actions fit narrow toolbars; optional run profiling shows a sortable function table with native markers and source navigation.
  - Web editor: the execute panel's features toggle selects the Greybel features a run enables (default terminal extension); turning it off runs with a vanilla Grey Hack terminal.
  - Web editor and VS Code output preview: scene regions have a collapse bar and a red dot for frames shown while collapsed; expanding shows the latest frame without changing program terminal sizes.
  - The guide explains that each printed line is at least 24 pixels high and that rows joined with `<br>` follow `<line-height>`, including negative-height placement by the last row; `atan` describes its two-argument form.
  - The guide documents terminal rich-text tags, block-glyph metrics and layering, mark layering and whitespace behavior, replacement-batch frame timing, overlay height and the final empty line.
  - Debugger stack frames use the interpreter's compiled function names instead of naming functions by their source location; after a debug launch compiles, the runtime checks each breakpoint against the compiled program, moves it to the next statement and reports the result (runtime 1.1 `BreakpointResolution`, `Breakpoint.request_line`). Breakpoints stop on `else if` conditions and `else` clauses.
  - Shadow warnings name the outer variable's defining file and line, including globals shared through `import_code`.
  - Web editor folder reloads compare file contents even when the modification time is unchanged, so rewrites within one timestamp are not skipped.
  - **Upgrade:** `Analyzer::signature_help` returns `Vec<SignatureHelp>`; `greybel_api_reference::reference()`, `search()` and `render()` are methods of `ApiReference::instance()`.
  - The language server and MCP `check` analyse with the project's build values of `#envar` and `#if` (`build.variables` and its variable files, plus `ASSET_FOLDER`). Hovering `#envar NAME` shows its value, the excluded `#if` branch is faded (`inactive-code`, a hint), and names the project doesn't set are reported (`unknown-envar`, a warning) with where to set them: `build.variables.values` of `greybel.json` or a file of `build.variables.files`. Variable files are watched.
  - A function local named like a global of another included or imported file is a hint (`shadowing-across-files`) instead of a `shadowing` warning, since a local never changes the global; the same name in one file stays a warning.
  - The guide explains that overlapping printed lines flicker in Grey Hack, that spaces at the end of a printed line aren't highlighted by `<mark>`, and that a key pressed while another is down stops `poll_input` from repeating that key.
  - The simulator's native regex engine matches lookbehinds that capture or contain backreferences right to left like .NET, including variable-length ones, in `replace`, `matches`, `split` and `is_match`, and stays fast on long strings; unsupported lookbehind features report an error instead of a non-match. Other patterns retain the existing engine path.
  - The simulator compiles a regular expression once and reuses it for the 15 most recently used patterns, as .NET does, so `replace`, `matches`, `split` and `is_match` called in a loop take far less time than in Grey Hack, as other built-in calls do.
  - A program that stops with a runtime error, including a launched program, prints Grey Hack's red `Runtime Error: <message> [<file> line <n>]` line followed by its call stack, one red `<file>:<line>` line per call from the innermost out, each naming the line that call runs, in the simulator as in the game; the guide's errors chapter shows it.
  - Values of declared types (`type` statements, `@type` and `@vtype` comments) report reading a member the type doesn't have as `unknown-member`, such as `Cannot find "versoin" in "GreybelUtil"; did you mean `version`?`. Members the program assigns on the type's values count as members; `extends map<K, V>` with a value type permits arbitrary keys.
  - Method parameters in type statements and parameters of function types can be optional, `put(id: number, count?: number): null`; an optional parameter accepts `null`.
  - An error inside a type statement no longer drops the statement, so its other members stay known and the line is not reported again as code.
  - `call-signature-mismatch` is on by default, not only in strict mode: a call passing a value that an annotated parameter (inline `name: Type` or `@param`) doesn't accept is a warning. Set it to `off` in `diagnostics` to restore the old behaviour.
  - The "Unused parameter" warning says to name the parameter with a leading `_` when callers need it, as for functions called through a table with one signature.
  - Collapsing the scene region in the VS Code preview and the web editor's run panel gives its height to the text area, which shows its newest lines beside the bar, and expanding it restores the text area; printed lines don't show under the region and its bar (terminal 1.1 `SetRegionCollapse`).
  - A VS Code preview opened or reopened after a run started shows its complete screen with scene and images, which the runtime rebuilds as terminal-extension commands and lines (terminal-text 1.1 `ReadScreen`, io 2.0 `ShowScreen`).
  - A VS Code run's job record saves its screen every few seconds during the run and when VS Code closes.
  - A run started without a measured VS Code preview or web editor run panel stays at the default 1000 × 600 terminal, which the preview or panel then centers (terminal 1.1 and preview 1.0 `SetTerminalSize`).
  - A preview opened after a run that changed its scene since the last `show` shows the frame the program last showed, with the changes waiting for the next `show`.
  - A preview or run panel lower than its terminal cuts the terminal on the side away from the text area, so the newest lines show.
  - A parsed file uses only the memory its syntax tree uses, so the language server stores files of long strings, such as built installers, in about a tenth of the memory.
  - The language server responds with `RequestCancelled` to a request the client cancels before it finishes, instead of computing it, and analyzes only the newest version of a document for diagnostics when edits arrive faster than it handles them.
  - Stop, pause and the editor's other requests reach a program whose loop calls only built-in functions that return at once, such as `wait_event` on a closed window or `get_shell`, in the simulator, the web editor and VS Code.
