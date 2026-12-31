# TypeScript apps

The pnpm workspace of the released TypeScript applications. `pnpm-workspace.yaml` links packages from [`common/ts`](../../common/ts) and [`greybel/ts`](../../greybel/ts); install and build those first. typeport's `@typeport/*` packages come from npm.

| App | Purpose |
|---|---|
| [`greybel-vs`](greybel-vs) | VS Code extension for desktop and the web, with WebAssembly programs and a native toolchain downloaded into the user's toolchain store. |
| [`greybel-editor-web`](greybel-editor-web) | CodeMirror web editor with language features, shared-world execution and debugging, transformation, API documentation, and project sharing. |
| [`greybel-api-reference-site`](greybel-api-reference-site) | Standalone API reference and scripting guide. Use `?filter=` to filter the reference and `?tab=guide` to open the guide. |
| [`greybel-home-site`](greybel-home-site) | The entry page of main.greyscript.org: links to the web editor, the API reference and the guide, and the latest GitHub release of each program, read in the browser. |

## Commands

Run from `apps/ts`:

```sh
pnpm install
pnpm test        # Vitest
pnpm typecheck
pnpm build       # every app into its dist/
pnpm format
pnpm format:check
pnpm --filter greybel-vs test:desktop   # VS Code end-to-end suites
pnpm --filter greybel-vs test:web
```

For `EDITOR_SERVICE_URL` and other build settings of the web editor, see [`greybel-editor-web`](greybel-editor-web/README.md#development).
