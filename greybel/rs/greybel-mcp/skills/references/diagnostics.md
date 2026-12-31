# Checking and fixing code

## `check`

`check` parses a program and the files it imports and runs the type analyzer on them, as the editor does. Pass `code`, `path`, or `project` with `entry`. Each problem comes back as `file:line:column: severity: message`, for example:

```
main.src:2:18: error: Cannot find "nme".
main.src:1:18: warning: Unused parameter "name".
```

Errors are syntax errors, unresolved names, wrong argument counts or types and similar; the program would fail or misbehave. Warnings flag likely mistakes, such as unused names, unreachable code or reading a key a map doesn't have. A shadow warning names the outer variable's defining file and line. A function local named like a global of another file is a hint (`shadowing-across-files`), since locals never change globals; `check` counts hints and lists them with `hints: true`. Run `check` after every change and before running the program; `No problems found.` means it found none.

The analyzer infers types from the code and from documentation comments. It doesn't report every misuse: an API call that can return `null` or an error string, such as `get_shell` with wrong credentials, isn't flagged when its result is used directly. A clean `check` doesn't prove the program works, so run it too.

## Quick fixes

For a file on disk:

1. `quick_fixes` with `path`, and optionally `line`, numbers the fixes the editor shows, such as `4. Change to "name" for main.src:2:18: Cannot find "nme".`
2. `apply_fix` with the same `path` and `line` (if one was given) and the fix's `fix` number writes it. `dry_run: true` shows the edits first.

Numbers change once a file changes, so call `quick_fixes` again after every `apply_fix` or edit.

## Ignoring a diagnostic

Fix the code rather than hiding a diagnostic. When a diagnostic is wrong for a good reason, `// @ignore <code>` on the line above (or at the end of the line) silences it, and `// @ignore-file <code>` silences it in the file. `quick_fixes` lists these comments with the right code. `diagnostics` in `greybel.json` changes a code's severity or turns it off for the project; change it only on the user's request.

## Strict mode and syntax features

With `strictMode: true` in `greybel.json`, `check` reports every Greybel extension, because the code must compile in Grey Hack's own editor. `syntax` in `greybel.json` turns single syntax features off, such as `{"ternary": false}`, and `check` then reports their use. The `syntax-features` chapter of the guide lists the feature names.
