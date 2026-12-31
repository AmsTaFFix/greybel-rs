import type { ApplyGuiOps, GuiEvent } from 'greybel-io-web';
import type { WindowAction } from 'greyhack-script-window-web';
import { BinaryWriter } from '@typeport/typecast-binary';
import type { Disposable, ViewColumn, WebviewPanel } from 'vscode';

import type { PageMessage, PanelMessage, WindowDescription } from './messages';

export interface ScriptWindowListener {
  onEvent(event: GuiEvent.Fields): void;
  /** `values` contains the last page values; closing the tab acts as the title-bar close. */
  onTabClose(values: Record<string, string>): void;
}

export class ScriptWindowPanel {
  readonly program: string;
  readonly #panel: WebviewPanel;
  readonly #requests = new Map<number, (message: PageMessage) => void>();
  readonly #listeners: Disposable[] = [];
  #listener: ScriptWindowListener | undefined;
  #values: Record<string, string> = {};
  #nextRequest = 1;
  #failure: string | undefined;
  /** A webview drops messages posted before its page listens. */
  #queue: PanelMessage[] | undefined = [];
  #isDisposed = false;

  constructor(panel: WebviewPanel, program: string) {
    this.#panel = panel;
    this.program = program;
    this.#listeners.push(
      panel.webview.onDidReceiveMessage((message: PageMessage) => this.#receive(message)),
      panel.onDidDispose(() => this.#handleDispose())
    );
  }

  get title(): string {
    return this.#panel.title;
  }

  get viewColumn(): ViewColumn | undefined {
    return this.#panel.viewColumn;
  }

  get isDisposed(): boolean {
    return this.#isDisposed;
  }

  get failure(): string | undefined {
    return this.#failure;
  }

  listen(listener: ScriptWindowListener): void {
    this.#listener = listener;
  }

  apply(message: ApplyGuiOps): void {
    const writer = new BinaryWriter();

    message.write(writer);
    this.#post({ type: 'apply', message: writer.getBytes() });
  }

  /** Returns the refusal, or `null` when the action is accepted. */
  async perform(action: WindowAction): Promise<string | null> {
    const message = await this.#request((request) => ({ type: 'perform', request, action }));

    return message.type === 'result' ? message.refusal : null;
  }

  async readDescription(): Promise<WindowDescription> {
    const message = await this.#request((request) => ({ type: 'readDescription', request }));

    if (message.type !== 'description') throw new Error(`the page returned ${message.type}`);

    return message.description;
  }

  /** The page loads when its tab first becomes visible. */
  reveal(): void {
    this.#panel.reveal(undefined, false);
  }

  /** Disposes the panel without sending an event. */
  dispose(): void {
    if (this.#isDisposed) return;

    this.#listener = undefined;
    this.#panel.dispose();
  }

  #receive(message: PageMessage): void {
    switch (message.type) {
      case 'ready':
        for (const item of this.#queue?.splice(0) ?? []) void this.#panel.webview.postMessage(item);
        this.#queue = undefined;
        break;
      case 'event':
        this.#listener?.onEvent(message.event);
        break;
      case 'values':
        this.#values = message.values;
        break;
      case 'failure':
        this.#failure = message.message;
        break;
      case 'result':
      case 'description':
        this.#requests.get(message.request)?.(message);
        this.#requests.delete(message.request);
        break;
    }
  }

  #request(create: (request: number) => PanelMessage): Promise<PageMessage> {
    if (this.#isDisposed) return Promise.reject(new Error('the script window is closed'));

    const request = this.#nextRequest++;

    return new Promise((resolve) => {
      this.#requests.set(request, resolve);
      this.#post(create(request));
    });
  }

  #post(message: PanelMessage): void {
    if (this.#isDisposed) return;

    if (this.#queue !== undefined) {
      this.#queue.push(message);

      return;
    }

    void this.#panel.webview.postMessage(message);
  }

  #handleDispose(): void {
    const listener = this.#listener;

    this.#isDisposed = true;
    this.#listener = undefined;
    while (this.#listeners.length > 0) this.#listeners.pop()?.dispose();
    for (const resolve of this.#requests.values()) resolve({ type: 'failure', message: 'the script window closed' });
    this.#requests.clear();
    listener?.onTabClose(this.#values);
  }
}
