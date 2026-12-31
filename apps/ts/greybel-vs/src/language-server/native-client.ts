import { Disposable, Uri } from 'vscode';
import { LanguageClient, LanguageClientOptions, ServerOptions, TransportKind } from 'vscode-languageclient/node';

import { NativeToolchain } from '../daemon/native-toolchain';
import { type WorkerFactory, WorkerScript } from '../daemon/web-assembly/worker';
import { LanguageServerConfiguration } from './configuration';
import type { LanguageServerHost } from './host';
import { LibraryUri } from './library-uri';
import { LanguageServerWorker } from './worker';

export class LanguageServer implements LanguageServerHost, Disposable {
  readonly #extensionUri: Uri;
  readonly #server: NativeToolchain | WorkerFactory;
  readonly #configuration = new LanguageServerConfiguration();
  #client: LanguageClient | undefined;
  #configurationWatcher: Disposable | undefined;

  constructor(extensionUri: Uri, server: NativeToolchain | WorkerFactory) {
    this.#extensionUri = extensionUri;
    this.#server = server;
  }

  dispose(): void {
    this.#configurationWatcher?.dispose();
    void this.#client?.stop();
  }

  async start(): Promise<LanguageClient> {
    const server = this.#server;
    const serverOptions: ServerOptions =
      server instanceof NativeToolchain
        ? { command: server.languageServerPath, args: [], transport: TransportKind.stdio }
        : () =>
            Promise.resolve(
              LanguageServerWorker.connect(new WorkerScript(this.#extensionUri, 'lsp-web', server).start())
            );

    const clientOptions: LanguageClientOptions = {
      documentSelector: [
        { scheme: 'file', language: 'greyscript' },
        { scheme: 'greybel', language: 'greyscript' }
      ],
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

    this.#client = new LanguageClient(
      'greyscript-language-server',
      'GreyScript Language Server',
      serverOptions,
      clientOptions
    );

    if (!(server instanceof NativeToolchain)) LanguageServerWorker.serveFiles(this.#client);
    this.#client.registerProposedFeatures();
    await this.#client.start();
    this.#configurationWatcher = this.#configuration.watch(this.#client);

    return this.#client;
  }
}
