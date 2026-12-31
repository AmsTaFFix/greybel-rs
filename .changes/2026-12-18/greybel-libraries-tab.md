---
duplex/api-reference: minor
rs/greybel-api-reference: minor
ts/greybel-api-reference-web: minor
ts/greybel-api-reference-site: minor
rs/greybel-type-analyzer: minor
rs/greybel-core: patch
rs/greybel-mcp: minor
---
# Greybel libraries tab

- The API reference has a third tab, "Greybel libraries", with a page for each public module (`greybel:admin`, `greybel:scene`, `greybel:terminal`, `greybel:util`) showing its summary, `#import` line, exported functions with their signatures and descriptions, and declared types, including those an internal module declares for its signatures, such as `KeyHistoryEntry` on `greybel:util`. Everything is generated from the modules' code through the type analyzer, so new modules appear without changes to the reference.
- Greybel's classes `admin`, `adminNetwork` and `adminComputer` move from the API tab to `greybel:admin`'s page, with their descriptions and examples.
- The API and libraries tabs share one search and tag filter. The tag filter lists only tags of the API tab's entries, so the `greybel` tag of the admin classes is no longer listed.
- The `greybel:util`, `greybel:scene` and `greybel:terminal` pages start with a runnable example, every player-facing function has an example, and examples come from `@example` blocks in the modules' doc comments. Links to library functions and types open the libraries tab, and a copied link carries `tab=libraries`.
- Protocol `api-reference` 1.1 adds `Overview.libraries`, `Entry.module` (the module whose page shows a type), and `Section.alias`, `Section.binding` (such as `scene`) and `Section.exports` (such as `admin | null`).
- MCP `api_search` and `api_reference` cover the library entries: `api_reference` takes `greybel:scene` (the page with its types), `scene.Image.blit` or `ImageColumn`, and a bare global name prefers the game's API, so `poll_input` stays `general.poll_input`.
- Type analyzer: a `type` statement's doc comment and the comments above its members describe the type and its members in hover, including aliases; `SemanticModel::type_definitions` lists the `type` statements as written, and `Analyzer::file_documentation` returns the doc comment that starts a file. The parser retains the comments inside a `type` statement's body.
