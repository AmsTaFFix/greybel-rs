import type { WorkerLike } from '@typeport/duplex-client-driver-worker';
import { Disposable, Uri } from 'vscode';
import { BaseLanguageClient, LanguageClientOptions, MessageTransports } from 'vscode-languageclient/lib/browser/main';

import { BrowserWorkerFactory, WorkerScript } from '../daemon/web-assembly/worker';
import { LanguageServerConfiguration } from './configuration';
import type { LanguageServerHost } from './host';
import { LibraryUri } from './library-uri';
import { LanguageServerWorker } from './worker';

class WorkerLanguageClient extends BaseLanguageClient {
  readonly #startWorker: () => WorkerLike;

  constructor(id: string, name: string, clientOptions: LanguageClientOptions, startWorker: () => WorkerLike) {
    super(id, name, clientOptions);
    this.#startWorker = startWorker;
  }

  protected createMessageTransports(_encoding: string): Promise<MessageTransports> {
    return Promise.resolve(LanguageServerWorker.connect(this.#startWorker()));
  }
}

export class LanguageServer implements LanguageServerHost, Disposable {
  readonly #extensionUri: Uri;
  readonly #configuration = new LanguageServerConfiguration();
  #client: BaseLanguageClient | undefined;
  #configurationWatcher: Disposable | undefined;

  constructor(extensionUri: Uri) {
    this.#extensionUri = extensionUri;
  }

  dispose(): void {
    this.#configurationWatcher?.dispose();
    void this.#client?.stop();
  }

  async start(): Promise<BaseLanguageClient> {
    this.#client = this.#createClient();

    this.#client.registerProposedFeatures();
    await this.#client.start();
    this.#configurationWatcher = this.#configuration.watch(this.#client);

    return this.#client;
  }

  #createClient(): BaseLanguageClient {
    const clientOptions: LanguageClientOptions = {
      documentSelector: [{ language: 'greyscript' }],
      diagnosticCollectionName: 'greyscript',
      uriConverters: LibraryUri.createConverters(),
      // The server validates all documents in this dialect (greybel-lsp's InitializationOptions).
      initializationOptions: { dialect: 'greyscript' },
      middleware: {
        ...this.#configuration.createMiddleware(),
        provideDocumentSemanticTokens: () => {
          return undefined;
        },
        provideFoldingRanges: () => {
          return undefined;
        }
      }
    };
    const client = new WorkerLanguageClient(
      'greyscript-language-server',
      'GreyScript Language Server',
      clientOptions,
      () => new WorkerScript(this.#extensionUri, 'lsp-web', new BrowserWorkerFactory()).start()
    );

    LanguageServerWorker.serveFiles(client);

    return client;
  }
}
