import vscode, { Uri } from 'vscode';

import { Feature } from '../feature';
import type { PageRequest, PanelEvent } from './messages';
import { createSetupPage } from './page';

export interface SetupHost {
  receive(request: PageRequest): Promise<void>;
}

export class SetupPanel extends Feature {
  static readonly VIEW = 'greybel.setup';
  static readonly TITLE = 'Grey Hack Setup';

  readonly #extensionUri: Uri;
  readonly #createHost: (post: (event: PanelEvent) => void) => SetupHost;
  readonly #onCompletion: () => void;
  #panel: vscode.WebviewPanel | undefined;

  constructor(
    extensionUri: Uri,
    createHost: (post: (event: PanelEvent) => void) => SetupHost,
    onCompletion: () => void
  ) {
    super();
    this.#extensionUri = extensionUri;
    this.#createHost = createHost;
    this.#onCompletion = onCompletion;
    this.register({ dispose: () => this.#panel?.dispose() });
  }

  show(): void {
    if (this.#panel !== undefined) {
      this.#panel.reveal();

      return;
    }

    const panel = vscode.window.createWebviewPanel(SetupPanel.VIEW, SetupPanel.TITLE, vscode.ViewColumn.Active, {
      enableScripts: true,
      retainContextWhenHidden: true,
      localResourceRoots: [Uri.joinPath(this.#extensionUri, 'dist')]
    });
    const host = this.#createHost((event) => {
      if (event.type === 'completion') this.#onCompletion();
      if (this.#panel !== panel) return;

      void panel.webview.postMessage(event);
    });

    panel.webview.onDidReceiveMessage((request: PageRequest) => host.receive(request));
    panel.webview.html = createSetupPage(panel.webview, this.#extensionUri);
    panel.onDidDispose(() => {
      if (this.#panel !== panel) return;

      this.#panel = undefined;
    });
    this.#panel = panel;
  }
}
