---
rs/greybel-core: minor
rs/greybel-documents: major
rs/greybel-type-analyzer: minor
rs/greybel-lsp: minor
rs/greybel-lsp-stdio: patch
rs/greybel-lsp-web: patch
ts/greybel-vs: patch
---

- The language server retains text and syntax trees only for open files, their imports and the programs that run them. For every other workspace file, it stores a symbol index containing resolved imports, symbols and a text hash. Workspace symbols, include quick fixes, import path completion and the programs a file's diagnostics come from read the index. Find references, go to definition, go to type definition, rename and document highlights read the files they need first, and a request waits while the editor reads them. On a large workspace this reduces memory use to the open programs, about one-third of the previous use on a 51-file project.
- The server retains analyses for open files' programs and the eight programs most recently used by requests. References, renames and definitions in other files no longer accumulate analyses. Once the messages of an edit are processed, the server frees the results of the previous version, so editing no longer stores two copies of a program's analysis.
- A file reports at most 1,000 diagnostics, then one "N more problems in this file".
- The workspace excludes the project's build output folder (`build.output` of `greybel.json`), so built files no longer show up in workspace symbols, find references or quick fixes, and a build no longer makes the server read and parse them again; a build file you open is still checked.
- The workspace search applies `exclude` from `greybel.json`. Before, a workspace with a `greybel.json` searched with the default exclusion and dropped the excluded files only afterwards.
- **Upgrade (greybel-documents):** `ParseResult::new` takes the text as `&Arc<str>`, which the syntax tree shares instead of copying it.
- `greybel-core`: `Parser::with_shared_source` parses an `Arc<str>` and shares it with the tree as its source.
- `greybel-documents`: `Workspace::db_mut`, and `SourceFile::set_parse_capacity` bounds the cached syntax trees.
- `greybel-type-analyzer`: `FileIndex` and `WorkspaceIndex` index the imports and symbols of files without their text, `Analyzer::with_sidx` includes them, `Analyzer::import_component` and `Analyzer::import_closure` list the files a request or program needs, `Database::retain` frees cached results outside the given files and the most recent analyses, and `Analyzer::program_diagnostic_omissions` and `Analysis::diagnostic_omissions` count the diagnostics beyond 1,000 of a kind in a file, which an analysis no longer stores.
