# api-reference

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

- # Greybel libraries tab

  - The API reference has a third tab, "Greybel libraries", with a page for each public module (`greybel:admin`, `greybel:scene`, `greybel:terminal`, `greybel:util`) showing its summary, `#import` line, exported functions with their signatures and descriptions, and declared types, including those an internal module declares for its signatures, such as `KeyHistoryEntry` on `greybel:util`. Everything is generated from the modules' code through the type analyzer, so new modules appear without changes to the reference.
  - Greybel's classes `admin`, `adminNetwork` and `adminComputer` move from the API tab to `greybel:admin`'s page, with their descriptions and examples.
  - The API and libraries tabs share one search and tag filter. The tag filter lists only tags of the API tab's entries, so the `greybel` tag of the admin classes is no longer listed.
  - The `greybel:util`, `greybel:scene` and `greybel:terminal` pages start with a runnable example, every player-facing function has an example, and examples come from `@example` blocks in the modules' doc comments. Links to library functions and types open the libraries tab, and a copied link carries `tab=libraries`.
  - Protocol `api-reference` 1.1 adds `Overview.libraries`, `Entry.module` (the module whose page shows a type), and `Section.alias`, `Section.binding` (such as `scene`) and `Section.exports` (such as `admin | null`).
  - MCP `api_search` and `api_reference` cover the library entries: `api_reference` takes `greybel:scene` (the page with its types), `scene.Image.blit` or `ImageColumn`, and a bare global name prefers the game's API, so `poll_input` stays `general.poll_input`.
  - Type analyzer: a `type` statement's doc comment and the comments above its members describe the type and its members in hover, including aliases; `SemanticModel::type_definitions` lists the `type` statements as written, and `Analyzer::file_documentation` returns the doc comment that starts a file. The parser retains the comments inside a `type` statement's body.
