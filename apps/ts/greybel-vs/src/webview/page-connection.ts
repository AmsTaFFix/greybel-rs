import { type PreparedPort, ProviderWorkerDriver } from '@typeport/duplex-provider-driver-worker';
import type { Transport } from '@typeport/duplex-transport';
import type { WebviewPanel } from 'vscode';

import { WebviewTarget } from './target';

export class PageConnection {
  readonly #attach: (transport: Transport) => void;
  readonly #panel: WebviewPanel;
  #page: PreparedPort | undefined;

  /** `attach` registers the channels of each page before its transport starts. */
  constructor(panel: WebviewPanel, attach: (transport: Transport) => void) {
    this.#panel = panel;
    this.#attach = attach;
    this.#page = this.#openPage();
    panel.onDidChangeViewState(() => {
      if (panel.visible) this.#page ??= this.#openPage();
      else this.close();
    });
    panel.onDidDispose(() => this.close());
  }

  close(): void {
    this.#page?.dispose();
    this.#page = undefined;
  }

  #openPage(): PreparedPort {
    const page = ProviderWorkerDriver.adopt(new WebviewTarget(this.#panel.webview));

    this.#attach(page.transport);
    page.start();

    return page;
  }
}
