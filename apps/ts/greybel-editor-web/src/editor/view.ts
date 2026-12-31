import { indentWithTab } from '@codemirror/commands';
import { indentUnit } from '@codemirror/language';
import { formatKeymap, type LSPClient } from '@codemirror/lsp-client';
import { EditorState, type Extension } from '@codemirror/state';
import { EditorView, keymap } from '@codemirror/view';
import { basicSetup } from 'codemirror';

import type { ProjectFileManager } from '../project-file-manager.js';
import { MANIFEST_PATH } from '../project/content.js';
import type { ManifestProblem } from '../project/manifest-problem.js';
import type { PathResolver } from '../project/paths.js';
import { BreakpointGutter } from './breakpoints.js';
import type { FileDisplay } from './project-workspace.js';
import type { ManifestLanguageSupport } from './manifest-language-support.js';
import { SemanticTokenHighlighter } from './semantic-tokens.js';
import { editorHighlightStyle, editorTheme } from './theme.js';

export interface ProjectEditorOptions {
  readonly files: ProjectFileManager;
  readonly client: LSPClient;
  readonly manifestLanguageSupport: ManifestLanguageSupport;
  readonly onBreakpointsChange: (path: string, lines: number[]) => void;
  readonly onTabsChange: () => void;
}

export interface SourcePosition {
  readonly path: string;
  readonly line: number;
}

const LIBRARY_SCHEME = 'greybel:';

export class ProjectEditor implements FileDisplay {
  readonly view: EditorView;
  readonly #options: ProjectEditorOptions;
  readonly #states = new Map<string, EditorState>();
  readonly #libraryModules = new Map<string, string>();
  readonly #breakpoints = new BreakpointGutter();
  readonly #semanticTokens = new SemanticTokenHighlighter();
  readonly #extensions: Extension;
  readonly #emptyState = EditorState.create({ extensions: [EditorState.readOnly.of(true), editorTheme] });

  #tabs: string[];
  #path: string | undefined;
  #stopPosition: SourcePosition | undefined;
  #framePosition: SourcePosition | undefined;
  #problem: ManifestProblem | undefined;

  constructor(parent: HTMLElement, options: ProjectEditorOptions) {
    this.#options = options;
    this.#extensions = [
      basicSetup,
      indentUnit.of('\t'),
      keymap.of([indentWithTab, ...formatKeymap]),
      editorTheme,
      editorHighlightStyle
    ];
    this.#path = options.files.entry;
    this.#tabs = [this.#path];
    this.view = new EditorView({ parent, state: this.#createState(this.#path) });
  }

  get #paths(): PathResolver {
    return this.#options.files.paths;
  }

  get tabs(): readonly string[] {
    return this.#tabs;
  }

  get path(): string | undefined {
    return this.#path;
  }

  get code(): string | undefined {
    return this.#path === undefined ? undefined : this.view.state.doc.toString();
  }

  open(path: string): void {
    if (
      path === this.#path ||
      (!this.#options.files.has(path) && path !== MANIFEST_PATH && !this.#libraryModules.has(path))
    )
      return;
    if (!this.#tabs.includes(path)) {
      const selectedIndex = this.#path === undefined ? this.#tabs.length - 1 : this.#tabs.indexOf(this.#path);

      this.#tabs = [...this.#tabs.slice(0, selectedIndex + 1), path, ...this.#tabs.slice(selectedIndex + 1)];
    }

    this.#show(path);
  }

  openAt(path: string, line: number): void {
    this.open(path);
    if (this.#path !== path || !Number.isInteger(line) || line < 1 || line > this.view.state.doc.lines) return;

    const target = this.view.state.doc.line(line);

    this.view.dispatch({ selection: { anchor: target.from }, scrollIntoView: true });
    this.view.focus();
  }

  async display(uri: string): Promise<EditorView | null> {
    if (uri.startsWith(LIBRARY_SCHEME) && !this.#libraryModules.has(uri)) {
      const source = await this.#options.client.request<{ uri: string }, string | null>('custom/library-module', {
        uri
      });

      if (source === null) return null;
      this.#libraryModules.set(uri, source);
    }

    const path = this.#libraryModules.has(uri) ? uri : this.#paths.resolvePath(uri);

    if (path === undefined) return null;
    this.open(path);

    return this.#path === path ? this.view : null;
  }

  close(path: string): void {
    const index = this.#tabs.indexOf(path);

    if (index < 0) return;
    this.#tabs = this.#tabs.filter((tab) => tab !== path);
    if (path === this.#path) {
      this.#show(this.#tabs[index] ?? this.#tabs[index - 1]);

      return;
    }

    this.#options.onTabsChange();
  }

  replace(path: string, code: string): void {
    const files = this.#options.files;

    if (!files.has(path)) return;
    if (path === this.#path) {
      this.view.dispatch({ changes: { from: 0, to: this.view.state.doc.length, insert: code } });

      return;
    }

    const state = this.#states.get(path);

    if (state !== undefined) {
      this.#states.set(path, state.update({ changes: { from: 0, to: state.doc.length, insert: code } }).state);
    }

    files.write(path, code);
  }

  rename(oldPath: string, newPath: string): string | undefined {
    const problem = this.#options.files.rename(oldPath, newPath);

    if (problem !== undefined || oldPath === newPath) return problem;
    this.#tabs = this.#tabs.map((tab) => (tab === oldPath ? newPath : tab));
    if (oldPath === this.#path) {
      const lines = this.#breakpoints.getLines(this.view.state);

      this.#path = newPath;
      this.view.setState(this.#breakpoints.restore(this.#createState(newPath), lines));
    } else {
      const state = this.#states.get(oldPath);

      this.#states.delete(oldPath);
      if (state !== undefined)
        this.#states.set(
          newPath,
          this.#breakpoints.restore(this.#createState(newPath), this.#breakpoints.getLines(state))
        );
    }

    if (this.#stopPosition?.path === oldPath) this.#stopPosition = { ...this.#stopPosition, path: newPath };
    if (this.#framePosition?.path === oldPath) this.#framePosition = { ...this.#framePosition, path: newPath };
    this.#showStop();
    this.#options.onTabsChange();

    return undefined;
  }

  delete(path: string): string | undefined {
    const problem = this.#options.files.delete(path);

    if (problem !== undefined) return problem;
    this.#states.delete(path);
    if (path !== this.#path) {
      this.close(path);

      return undefined;
    }

    const index = this.#tabs.indexOf(path);

    this.#tabs = this.#tabs.filter((tab) => tab !== path);
    this.#path = undefined;
    this.#show(this.#tabs[index] ?? this.#tabs[index - 1]);

    return undefined;
  }

  /** One-based lines. */
  getBreakpoints(): Map<string, number[]> {
    const states = new Map(this.#states);

    if (this.#path !== undefined) states.set(this.#path, this.view.state);

    return new Map(
      [...states]
        .filter(([path]) => this.#paths.isScript(path))
        .map(([path, state]): [string, number[]] => [this.#paths.resolveUri(path), this.#breakpoints.getLines(state)])
    );
  }

  showProblem(problem: ManifestProblem | undefined): void {
    this.#problem = problem;
    this.#showProblem();
  }

  showStop(stopPosition: SourcePosition | undefined, framePosition?: SourcePosition): void {
    this.#stopPosition = stopPosition;
    this.#framePosition = framePosition;

    const target = framePosition ?? stopPosition;

    if (target !== undefined && target.path !== this.#path) this.open(target.path);
    this.#showStop();
  }

  insertCode(code: string): void {
    if (this.#path === undefined || this.#paths.isManifest(this.#path)) this.open(this.#options.files.entry);

    const { from, to } = this.view.state.selection.main;
    const line = this.view.state.doc.lineAt(from);
    const prefix = from === line.from ? '' : '\n';

    this.view.dispatch({
      changes: { from, to, insert: `${prefix}${code}\n` },
      scrollIntoView: true
    });
    this.view.focus();
  }

  destroy(): void {
    this.view.destroy();
  }

  #show(path: string | undefined): void {
    if (this.#path !== undefined && this.#path !== path) this.#states.set(this.#path, this.view.state);
    this.#path = path;
    if (path === undefined) {
      this.view.setState(this.#emptyState);
    } else {
      this.view.setState(this.#states.get(path) ?? this.#createState(path));
      this.#states.delete(path);
    }

    this.#showStop();
    this.#showProblem();
    this.#options.onTabsChange();
  }

  #showStop(): void {
    if (this.#path === undefined || this.#paths.isManifest(this.#path)) return;
    this.#breakpoints.showStopLines(
      this.view,
      this.#stopPosition?.path === this.#path ? this.#stopPosition.line : undefined,
      this.#framePosition?.path === this.#path ? this.#framePosition.line : undefined
    );
  }

  #showProblem(): void {
    if (this.#path === undefined || !this.#paths.isManifest(this.#path)) return;
    this.view.dispatch(
      this.#options.manifestLanguageSupport.createProblemUpdate(
        this.view.state,
        this.#problem?.path === this.#path ? this.#problem : undefined
      )
    );
  }

  #createState(path: string): EditorState {
    const { files, client, onBreakpointsChange } = this.#options;

    if (this.#paths.isManifest(path)) {
      return EditorState.create({
        doc: files.read(path) ?? files.createManifestText(),
        extensions: [
          basicSetup,
          keymap.of([indentWithTab]),
          editorTheme,
          editorHighlightStyle,
          this.#options.manifestLanguageSupport.createExtension(),
          EditorView.updateListener.of((update) => {
            if (!update.docChanged) return;

            const code = update.state.doc.toString();

            if (files.has(path)) files.write(path, code);
            else files.create(path, code);
          })
        ]
      });
    }

    const librarySource = this.#libraryModules.get(path);

    if (librarySource !== undefined) {
      return EditorState.create({
        doc: librarySource,
        extensions: [
          this.#extensions,
          EditorState.readOnly.of(true),
          client.plugin(path, 'greyscript'),
          this.#semanticTokens.createExtension()
        ]
      });
    }

    if (!this.#paths.isScript(path)) {
      return EditorState.create({
        doc: files.read(path) ?? '',
        extensions: [
          basicSetup,
          keymap.of([indentWithTab]),
          editorTheme,
          editorHighlightStyle,
          EditorView.updateListener.of((update) => {
            if (!update.docChanged) return;
            files.write(path, update.state.doc.toString());
          })
        ]
      });
    }

    return EditorState.create({
      doc: files.read(path) ?? '',
      extensions: [
        this.#extensions,
        client.plugin(this.#paths.resolveUri(path), 'greyscript'),
        this.#semanticTokens.createExtension(),
        this.#breakpoints.createExtension((lines) => onBreakpointsChange(path, lines)),
        EditorView.updateListener.of((update) => {
          if (!update.docChanged) return;
          files.write(path, update.state.doc.toString());
        })
      ]
    });
  }
}
