import type { GuiEvent, GuiOp } from 'greybel-io-web';
import vscode, { type Memento, type Uri } from 'vscode';

import { Feature } from '../feature';
import { createScriptWindowPage } from './page';
import { ScriptWindowPanel } from './panel';
import { type RunWindowFactory, RunWindowManager, type ScriptWindowOpener } from './run-window-manager';

export interface PreviewPlacement {
  readonly viewColumn: vscode.ViewColumn | undefined;
}

/** Uses the game's `script:<program>` placement, then the preview column, then beside the editor. */
export class ScriptWindowManager extends Feature implements RunWindowFactory, ScriptWindowOpener {
  static readonly COLUMNS_KEY = 'greybel.scriptWindow.columns';
  /** The game's `WindowPlacementManager` stores 50 script placements. */
  static readonly MAX_PLACEMENTS = 50;

  readonly #extensionUri: Uri;
  readonly #state: Memento;
  readonly #preview: PreviewPlacement;
  readonly #panels = new Set<ScriptWindowPanel>();

  constructor(extensionUri: Uri, state: Memento, preview: PreviewPlacement) {
    super();
    this.#extensionUri = extensionUri;
    this.#state = state;
    this.#preview = preview;
    this.register({ dispose: () => this.#panels.forEach((panel) => panel.dispose()) });
  }

  /** Oldest first. */
  get panels(): readonly ScriptWindowPanel[] {
    return [...this.#panels];
  }

  createRun(send: (event: GuiEvent.Fields) => void): RunWindowManager {
    return new RunWindowManager(this, send);
  }

  open(window: GuiOp.CreateWindow): ScriptWindowPanel {
    const { program } = window;
    const title = window.title || program;
    const panel = vscode.window.createWebviewPanel(
      'greyHackScriptWindow',
      title,
      {
        viewColumn: this.#readColumn(program) ?? this.#preview.viewColumn ?? vscode.ViewColumn.Beside,
        preserveFocus: false
      },
      {
        enableScripts: true,
        localResourceRoots: [this.#extensionUri],
        retainContextWhenHidden: true
      }
    );

    panel.webview.html = createScriptWindowPage(panel.webview, this.#extensionUri, title);

    const scriptWindow = new ScriptWindowPanel(panel, program);

    this.#panels.add(scriptWindow);
    this.#writeColumn(program, panel.viewColumn);
    panel.onDidChangeViewState(() => this.#writeColumn(program, panel.viewColumn));
    panel.onDidDispose(() => this.#panels.delete(scriptWindow));

    return scriptWindow;
  }

  #readColumns(): Map<string, vscode.ViewColumn> {
    return new Map(this.#state.get<[string, vscode.ViewColumn][]>(ScriptWindowManager.COLUMNS_KEY) ?? []);
  }

  #readColumn(program: string): vscode.ViewColumn | undefined {
    return this.#readColumns().get(program);
  }

  /** Matches the game: append new programs, evict entries beyond the limit, and retain existing positions. */
  #writeColumn(program: string, column: vscode.ViewColumn | undefined): void {
    const columns = this.#readColumns();

    if (column === undefined || columns.get(program) === column) return;

    columns.set(program, column);
    void this.#state.update(ScriptWindowManager.COLUMNS_KEY, [...columns].slice(-ScriptWindowManager.MAX_PLACEMENTS));
  }
}
