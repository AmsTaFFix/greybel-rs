import type { MessageListener, MessageTarget } from '@typeport/duplex-transport-worker';

import type { VsCodeApi } from './vscode-api';

export class ExtensionTarget implements MessageTarget {
  readonly #vscode: VsCodeApi;

  constructor(vscode: VsCodeApi) {
    this.#vscode = vscode;
  }

  postMessage(message: unknown): void {
    this.#vscode.postMessage(message);
  }

  addEventListener(type: 'message', listener: MessageListener): void {
    window.addEventListener(type, listener);
  }

  removeEventListener(type: 'message', listener: MessageListener): void {
    window.removeEventListener(type, listener);
  }
}
