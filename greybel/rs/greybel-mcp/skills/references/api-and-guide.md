# API reference and scripting guide

GreyScript is Grey Hack's dialect of MiniScript. Its API (shells, computers, files, networks, libraries, crypto, mail) is large and differs from other languages, so look up every function, method and property before using it instead of guessing names, arguments or return values.

## API

1. `api_search` with part of a name, such as `{"query": "scan"}`, lists the matching types and members as `type.member`.
2. `api_reference` with a type (`{"name": "shell"}`) or member (`{"name": "shell.host_computer"}`) returns its signature, description, return values including error strings, and examples. A bare global name such as `{"name": "poll_input"}` resolves to `general.poll_input` when it is unambiguous; ambiguous or unknown names name up to three close matches when found.

The same tools cover Greybel's library modules: `{"name": "greybel:scene"}` returns the module's functions and the classes and types it declares, `{"name": "scene.palette"}` one function by the name the module's code gives it, `{"name": "Image"}` one class with its fields and methods, `{"name": "scene.Image.blit"}` or `{"name": "Image.blit"}` one method, and `{"name": "ImageColumn"}` one type. `greybel:admin`'s page also lists the classes of the admin object it exports.

Global functions such as `get_shell`, `print` or `user_input` are members of `general`: `{"name": "general.get_shell"}`. Bare names work when unique, but use the qualified form in documentation and examples. Many API calls return `null` or an error string instead of failing, so check results with `typeof` or `isa` before using them; the reference lists what each call can return.

## Guide

`guide_read` without arguments lists the chapters and their sections. `guide_search` with words, such as `{"query": "destructuring for loop"}`, returns matching sections with those containing more of the words first; read one with `guide_read` and `chapter` plus `section`; `section` alone finds the section in whichever chapter has it.

| Chapter id | Read it for |
|---|---|
| `syntax`, `values`, `type-conversion`, `operators`, `variables`, `control-flow`, `functions`, `classes` | The language itself |
| `errors` | Runtime errors, reads that give `null`, interpreter quirks: read it before debugging surprising behaviour |
| `greybel` | `#include`, `#include_once`, `#import`, `#envar`, `#if`, the `debugger` statement |
| `terminal-extension` | Where Greybel's terminal extension works, setting up the message hook, turning it on and off (`run.features`, `features`), fallbacks for players without it, input delays and measuring performance in the game |
| `greybel-libraries` | The modules Greybel ships (`#import greybel from "greybel:util"`, `greybel:terminal`, `greybel:scene`, and the simulator-only `greybel:admin`) and checking for its terminal extension with `greybel.init` |
| `syntax-features` | Greybel's syntax features (templates, `let`/`const`, destructuring, `switch`, classes, types) and turning them off |
| `documentation-comments` | `@param`, `@return`, `@type` comments for the type analyzer, and `// @ignore` |
| `greyscript` | `params`, `user_input`, `poll_input`, `wait`, terminal output and its limits, `launch`, `import_code`, file permissions |
| `script-windows` | Grey Hack's script windows (`create_window`): widgets, events, `wait_event` versus `poll_event`, the limits and pacing, when a window closes, and where Greybel shows it |
| `exploits` | `overflow`, libraries, zero-days and firewalls |
| `tools` | `greybel.json`, profiles, the CLI, VS Code and this MCP server |

## Greybel syntax and Grey Hack

Greybel accepts syntax Grey Hack's compiler doesn't (the `syntax-features` chapter, plus `#include`, `#include_once`, `#import`, `+=` and `&`). `build` writes it as plain GreyScript, so built programs run in the game, but source pasted directly into the game's code editor must not use it. When the user's code must compile in the game unchanged, or `greybel.json` sets `strictMode: true`, write plain GreyScript only; `check` reports what strict mode rejects.
