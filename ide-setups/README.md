# Editor setups

These ready-to-use setups run the Greybel language server, `greybel-lsp`, in editors other than VS Code. For VS Code,
install the extension instead; see the [VS Code guide](../docs/vscode.md).

| Editor | Setup | Install |
|---|---|---|
| Neovim 0.10 or later | [`neovim/greybel.lua`](neovim/greybel.lua) | Copy to `~/.config/nvim/after/plugin/`. |
| Emacs 29 or later (Eglot) | [`emacs/greybel.el`](emacs/greybel.el) | `(load "/path/to/greybel.el")` in `init.el`. |
| Helix 25.07 or later | [`helix/languages.toml`](helix/languages.toml) | Add to `~/.config/helix/languages.toml`. |
| JetBrains IDEs 2024.2 or later (LSP4IJ) | [`jetbrains/`](jetbrains) | See [JetBrains IDEs](#jetbrains-ides). |
| Sublime Text 4 (LSP) | [`sublime-text/`](sublime-text) | See [Sublime Text](#sublime-text). |

Each setup declares the `.src` file type, which none of these editors knows, and starts `greybel-lsp --stdio` from
`PATH`. Write the full path instead if `greybel-lsp` isn't on `PATH`. Add the `gs` or `ms` extension if the project
uses it. Neovim, Emacs and Helix use `greybel.json` as a root marker. The Neovim setup needs no nvim-lspconfig; on 0.11
or later it uses `vim.lsp.config` and `vim.lsp.enable`.

The JetBrains and Sublime Text setups carry copies of the GreyScript TextMate grammar,
[`greybel/ts/greyscript-textmate/src/greyscript.tmLanguage.json`](../greybel/ts/greyscript-textmate/src/greyscript.tmLanguage.json),
so downloading their files is enough. [`make-grammars.ts`](make-grammars.ts) writes the copies: after a change of the
grammar, run `node ide-setups/make-grammars.ts`; `--check` names each copy that differs.

### JetBrains IDEs

IntelliJ IDEA Community and the other JetBrains IDEs, with the free [LSP4IJ](https://plugins.jetbrains.com/plugin/23257-lsp4ij)
plugin:

1. Install LSP4IJ in *Settings | Plugins*.
2. For highlighting, download the [`jetbrains/textmate`](jetbrains/textmate) folder and add it in *Settings | Editor |
   TextMate Bundles* with `+`.
3. Download the [`jetbrains/lsp4ij`](jetbrains/lsp4ij) folder. In *Settings | Languages & Frameworks | Language
   Servers*, click `+`, choose *Import from custom template...* in *Template*, select the folder, and click *OK*. The template maps `*.src` to
   the language id `greyscript`, sends `{"dialect": "greyscript"}` as the initialization options, and responds to
   `workspace/configuration` with the settings from the server's *Configuration* tab (`settings.json`).

### Sublime Text

Sublime Text 4 with the [LSP](https://packagecontrol.io/packages/LSP) package:

1. Install LSP with *Package Control: Install Package*.
2. For highlighting, download [`sublime-text/GreyScript.tmLanguage`](sublime-text/GreyScript.tmLanguage) into the
   `User` package, which *Preferences | Browse Packages...* opens. Sublime Text can't read `patterns` inside a
   capture, so captured text, such as a type after `:`, receives only the capture's own color.
3. Merge [`sublime-text/LSP.sublime-settings`](sublime-text/LSP.sublime-settings) into *Preferences | Package
   Settings | LSP | Settings*. It turns on LSP's `semantic_highlighting`, which is a global setting of LSP, and maps
   the server's token types `constant` and `punctuator`, which LSP doesn't know, to scopes.

### VSCodium, Cursor and Windsurf

These install the Greybel extension, `ayecue.greybel-vs`, from [Open VSX](https://open-vsx.org/extension/ayecue/greybel-vs)
like VS Code does from its marketplace, and need no setup: search for Greybel in the extensions view, or run
`codium --install-extension ayecue.greybel-vs`.

## The server

Get `greybel-lsp` from one of:

- the `greybel-lsp` archive of a [release](https://github.com/ayecue/greybel-rs/releases), or the `greybel` archive,
  which contains it;
- the toolchain store, once `greybel` has installed its programs: `greybel/toolchains/<version>/greybel-lsp` in the
  user's data folder (`~/Library/Application Support` on macOS, `%APPDATA%` on Windows, `$XDG_DATA_HOME` or
  `~/.local/share` elsewhere), or under `GREYBEL_TOOLCHAINS`;
- `cargo install --path apps/rs/greybel-lsp-stdio --locked` in this repository.

Its command line and initialization options are in [greybel-lsp-stdio](../apps/rs/greybel-lsp-stdio/README.md).

The server finds the `greybel.json` above each file it opens, also outside the workspace folders, so the root marker
only decides which files share one server. A file without a project works on its own. The server doesn't use
`textDocument/didSave`: it watches files through `workspace/didChangeWatchedFiles` when the editor offers it, and
otherwise reads a file again when the editor closes it.

## Settings

The server reads the `greybel` settings section through `workspace/configuration` or
`workspace/didChangeConfiguration`, as declared in
[`schemas/language-server/model.schema`](../schemas/language-server/model.schema). Each setup shows where it goes.

| Key | |
|---|---|
| `source` | The source settings of `greybel.json`: `extensions`, `exclude`, `strictMode`, `syntax`, `diagnostics`, `format`. |
| `features` | Turns `formatting`, `completion`, `hoverDocumentation` or `diagnostics` off. |
| `inlayHints` | Turns `variableTypes`, `parameterNames`, `parameterTypes` or `returnTypes` off. |

Keys are camelCase. Omitted keys use their defaults; an omitted `greybel` section, `null` or `[]` selects all defaults.
Settings the server can't read are reported with `window/showMessage` and ignored.

```json
{ "source": { "extensions": ["src"], "diagnostics": { "shadowing": "off" } }, "features": { "formatting": false } }
```

## Features per editor

Tested with Neovim 0.10.1, 0.11.7 and 0.13.0, Emacs 29.4, Helix 25.07.1, IntelliJ IDEA Community 2024.2.4 with
LSP4IJ 0.30.3, and Sublime Text 4200 with LSP 2.16.0. In IntelliJ and Sublime Text, only the start of the server,
diagnostics, semantic highlighting and the TextMate highlighting were tested, and the LSP4IJ template was imported by
a script through LSP4IJ's template import, which the dialog uses; "untested" marks every other feature.

| Feature | Neovim | Emacs (Eglot) | Helix | JetBrains (LSP4IJ) | Sublime Text (LSP) |
|---|---|---|---|---|---|
| Diagnostics | yes | yes | yes | yes | yes |
| Hover, completion, signature help | yes | yes | yes | untested | untested |
| Definition, references, rename across files | yes | yes | yes | untested | untested |
| Document symbols, formatting | yes | yes | yes | untested | untested |
| Inlay hints | `vim.lsp.inlay_hint.enable()` | `eglot-inlay-hints-mode` | `display-inlay-hints = true` in `[editor.lsp]` of `config.toml` | untested | untested |
| Semantic highlighting | yes | no | no | yes, on by default | yes, with `semantic_highlighting` |
| Syntax highlighting | through semantic highlighting | no | no | TextMate bundle | `GreyScript.tmLanguage` |

There is no tree-sitter grammar, so Emacs and Helix show the code without highlighting. Eglot shows hovers as plain
text unless `markdown-mode` is installed. LSP4IJ colors only the standard token types, so `constant` and
`punctuator` use their TextMate colors.
