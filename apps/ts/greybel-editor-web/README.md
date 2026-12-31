# greybel-editor-web

A browser GreyScript editor with language-server features, multi-file projects, execution, debugging, transformation, API documentation and sharing. Language processing, builds, runtimes and the simulated world run in WebAssembly workers.

## Features

- **Files and tabs:** nested files and an entry file; each file's editing state and breakpoints survive closing its tab.
- **Settings:** the project's `greybel.json` contains the run, transform and diagnostic settings, as in the CLI and greybel-vs. It is listed with its template until the first edit creates it, and edited with completion and hovers from its schema. Problems greybel-lsp reports in it show on their line; the last valid settings apply until they are fixed.
- **Editing:** CodeMirror 6 with semantic highlighting, completion, hover, signature help, diagnostics, definitions, references, rename and formatting across project files.
- **Run and debug:** run with the `run` settings of `greybel.json`, set breakpoints in any file, inspect stacks and variables, and evaluate code while stopped.
- **Terminals:** several terminals, each running its own script (the entry file by default) with its own profile. They share one persistent simulated world generated from `run.seed`; **New world** stops the programs and regenerates it. **Copy** copies a terminal's text without formatting.
- **Script windows:** a program's `create_window` window opens above the execute panel once the program calls `show`, in Grey Hack's default look. Its fields, widgets, Tab, Enter and Space work as in the game, and the program receives the events through `wait_event` and `poll_event`. The close button sends `close`; the window is removed when the run ends. `run.streaming` censors addresses as Grey Hack's Streaming Mode does.
- **Build and transform:** **Build** builds the `entries` of `greybel.json` (or the entry file) with imports and installer scripts, as `greybel build` does; **Download** saves the output as a ZIP file. **Transform** transforms the current file alone. Both use the `build` settings. Importing into Grey Hack needs the CLI or VS Code, since a browser can't reach the message hook.
- **Local folders:** **Open folder** opens a folder's scripts (`.src`, `.gs`, `.ms`), `greybel.json` and `.env` files and the assets matched by `build.assets.files`, without hidden folders and `node_modules`. In Chromium browsers, **Save to disk** writes the project back after confirming deletions and files changed on disk, and changes made on disk are loaded when the page regains focus unless the file also changed in the editor. The folder reopens after a reload. Other browsers open folders read-only. **Download** saves the project as a ZIP file.
- **Loading:** the toolbar shows the parts still loading their WebAssembly or failed to; Run, Debug, Build and Transform wait for their parts.
- **Layout:** splitters resize the panes by dragging or with the arrow keys; a double click resets one. Sizes are stored in local storage.
- **Sharing and storage:** share a project in a `?c=` link, or save it to an optional editor service for an `?id=` link. The last edited project is stored in local storage, or in IndexedDB with its local folder.

Imports use project paths such as `import_code("/lib/util.src")` or paths relative to the importing file such as `#include "util.src"`. Single-file `main.src` projects are stored as plain code, as in greybel-js; multi-file projects as a versioned JSON document. Both work in links and saved projects.

## Development

From `apps/ts`, after installing and building the linked TypeScript workspaces:

```sh
pnpm --filter "greybel-editor-web^..." build   # build dependent workers and WebAssembly
pnpm --filter greybel-editor-web dev           # start Vite
pnpm --filter greybel-editor-web build         # write the static site to dist/
pnpm --filter greybel-editor-web preview       # serve the production build
pnpm --filter greybel-editor-web test          # build in test mode and run Vitest/Playwright in Chromium
```

`EDITOR_SERVICE_URL` enables **Save**, which stores the project in [greybel-editor-service](../../rs/greybel-editor-service/README.md) and opens it from `?id=`. Without it, only `?c=` links share projects. `.env.production` sets the deployed service for `build`; `.env.test` sets the address where the tests run their own service. Override it at build time:

```sh
EDITOR_SERVICE_URL=http://localhost:8080 pnpm --filter greybel-editor-web build
```

`WASM_BASE_URL` points the production build's `.wasm` URLs at another folder; CI sets it to the DigitalOcean Spaces folder it uploads them to ([CI and releases](../../../docs/ci.md)).
