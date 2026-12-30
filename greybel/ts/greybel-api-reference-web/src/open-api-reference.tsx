import {
  ClientWorkerDriver,
  type MessageTarget,
  type PreparedPort,
  type WorkerHost
} from '@typeport/duplex-client-driver-worker';
import { render } from 'preact';
import { serveWasm, type WasmSource } from 'wasm-host/worker';

import styles from './api-reference.css?inline';
import { App } from './components/app.js';
import { ReferenceTab } from './components/tabs.js';
import { Link } from './api-reference.client.generated.js';
import { ReaderChannel } from './api-reference.client.generated.js';
import { OpenDocument, PageChannel } from './workbench.client.generated.js';
import ApiReferenceWorker from './worker.ts?worker&inline';

const STYLE_ID = 'api-reference-styles';

export interface ApiReferenceOptions {
  readonly wasm: WasmSource | PromiseLike<WasmSource>;

  readonly editor?: MessageTarget;

  readonly documentationUrl?: string;

  readonly query?: string;

  readonly excludedTags?: readonly string[];

  readonly onExcludedTagsChange?: (tags: readonly string[]) => void;

  readonly anchor?: string;

  readonly tab?: ReferenceTab;

  readonly onTabChange?: (tab: ReferenceTab) => void;

  readonly repositoryUrl?: string;

  readonly logoUrl?: string;
}

export interface ApiReference {
  readonly ready: Promise<void>;

  close(): void;
}

export function openApiReference(root: HTMLElement, options: ApiReferenceOptions): ApiReference {
  return new ApiReferenceView(root, options);
}

class ApiReferenceView implements ApiReference {
  readonly ready: Promise<void>;

  readonly #root: HTMLElement;
  readonly #host: WorkerHost<{ reader: ReaderChannel }>;
  readonly #editor?: PreparedPort;
  readonly #editorChannel?: PageChannel;
  readonly #documentationUrl?: string;

  constructor(root: HTMLElement, options: ApiReferenceOptions) {
    const { editor, documentationUrl } = options;
    const worker = new ApiReferenceWorker();

    this.#root = root;
    this.#documentationUrl = documentationUrl;

    serveWasm(worker, options.wasm);

    this.#host = ClientWorkerDriver.connect(worker, { reader: (transport) => new ReaderChannel(transport) });
    this.#editor = editor === undefined ? undefined : ClientWorkerDriver.adopt(editor);

    const editorChannel = this.#editor === undefined ? undefined : new PageChannel(this.#editor.transport);

    this.#editorChannel = editorChannel;
    this.#editor?.start();

    this.#adoptStyles(root.ownerDocument);
    root.classList.add('api-reference');

    this.ready = new Promise<void>((resolve, reject) =>
      render(
        <App
          reader={this.#host.channels.reader}
          query={options.query ?? ''}
          excludedTags={new Set(options.excludedTags ?? ['detached'])}
          onExcludedTagsChange={options.onExcludedTagsChange}
          tab={options.tab ?? ReferenceTab.Api}
          onTabChange={options.onTabChange}
          repositoryUrl={options.repositoryUrl}
          logoUrl={options.logoUrl}
          onComplete={resolve}
          onFailure={reject}
          openExample={
            editorChannel === undefined
              ? undefined
              : (content) => void editorChannel.send(new OpenDocument({ content }))
          }
          anchor={options.anchor}
          copyLink={documentationUrl === undefined ? undefined : (link, tab) => this.#copyLink(link, tab)}
        />,
        root
      )
    );
  }

  close(): void {
    render(null, this.#root);
    this.#editorChannel?.close();
    this.#editor?.dispose();
    this.#host.close();
  }

  #copyLink(link: Link, tab: ReferenceTab): void {
    if (this.#documentationUrl === undefined) return;

    const url = new URL(this.#documentationUrl);

    if (link instanceof Link.Member) {
      url.searchParams.set('filter', `${link.owner}.${link.name}`);
      if (tab === ReferenceTab.Libraries) url.searchParams.set('tab', tab);
    } else if (link instanceof Link.Page) {
      url.searchParams.set('tab', ReferenceTab.Guide);
      url.hash = link.anchor;
    } else {
      return;
    }

    void navigator.clipboard.writeText(url.toString());
  }

  #adoptStyles(doc: Document): void {
    if (doc.getElementById(STYLE_ID) !== null) return;

    const style = doc.createElement('style');

    style.id = STYLE_ID;
    style.textContent = styles;
    doc.head.append(style);
  }
}
