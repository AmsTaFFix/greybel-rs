# handle-error

## 1.0.0 · 2026-12-18

### Major changes

- Methods that aren't getters start with a verb; constructors are `new` / `from_*` in Rust and `create*` in TypeScript and C#.

  - emitter: `NextEmitter` is `OneShotEmitter`. handle-error: `provider` is `createReporter`, `Ctx` is `ErrorHandlerContext`. wasm-host: `wasmWorker` is `createWasmWorkerConfig`.
  - greybel-core: `NodeFieldContainer::for_each_child` is `visit_children`. The one-line `if` form is named shorthand: the `shortcut` field of `If`, `IfClause` and `ElseClause` is `shorthand`, `Version::single_line_else_if` is `shorthand_else_if`, `KeywordDiagnostic::LoopInSingleLineIf` is `LoopInShorthandIf`, and the node type names `IfShortcutStatement`, `IfShortcutClause`, `ElseifShortcutClause` and `ElseShortcutClause` are `IfShorthandStatement`, `IfShorthandClause`, `ElseifShorthandClause` and `ElseShorthandClause`; the diagnostics read "loop is invalid within a shorthand 'if'" and "a shorthand 'if' can't continue with 'else if'". greybel-transpiler: `EmitState::is_shortcut` is `is_shorthand`.
  - builder protocol 2.0: `TranspileSettings.excluded_names` and `disabled_syntax` are `name_exclusions` and `syntax_exclusions` (renames recorded in its migration).
  - `greybel_builder::build`, `import` and `transform` are `BuildRun::new(message, observer).run(files)`, `ImportRun::new(message, observer).run(files)` and `Transform::run`; `greybel_mcp::serve(options)` is `Server::new(options).serve_stdio()`.
