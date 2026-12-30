import { LSPClient, languageServerExtensions } from '@codemirror/lsp-client';
import { ClientWorkerDriver, type WorkerHost } from '@typeport/duplex-client-driver-worker';
import { ClientChannel } from 'greybel-lsp-web';
import serverScript from 'greybel-lsp-web/worker.js?url';
import serverWasm from 'greybel-lsp-web/greybel-lsp-web.wasm?url';

import type { ProjectFileManager } from '../project-file-manager.js';
import type { FileChange } from '../project/event.js';
import type { WasmLoader } from '../wasm.js';
import { ProjectWorkspace } from './project-workspace.js';
import { ServerTransport } from './server-transport.js';
import type { TooltipHighlighter } from './tooltip/highlighter.js';

/** Initial project analysis can exceed the LSP client's 3-second default timeout on busy machines. */
const REQUEST_TIMEOUT = 30_000;

const FILE_CHANGE_TYPES: Readonly<Record<FileChange['kind'], number>> = { creation: 1, deletion: 3 };

export class LanguageServer {
  readonly client: LSPClient;
  readonly workspace: ProjectWorkspace;

  readonly #host: Promise<WorkerHost<{ server: ClientChannel }>>;
  readonly #unsubscribe: () => void;

  #isInactive = false;

  constructor(files: ProjectFileManager, wasm: WasmLoader, highlighter: TooltipHighlighter) {
    this.client = new LSPClient({
      rootUri: files.paths.rootUri,
      timeout: REQUEST_TIMEOUT,
      initializationOptions: { dialect: 'greyscript' },
      extensions: languageServerExtensions(),
      highlightLanguage: (name) => highlighter.findLanguage(name),
      workspace: (client) => new ProjectWorkspace(client)
    });
    this.workspace = this.client.workspace as ProjectWorkspace;
    this.#host = wasm
      .startWorker('language server', serverScript, serverWasm)
      .then((worker) => ClientWorkerDriver.connect(worker, { server: (transport) => new ClientChannel(transport) }));
    wasm.track('language server', this.client.initializing);
    void this.#host.then((host) => {
      if (this.#isInactive) return;
      this.client.connect(new ServerTransport(host.channels.server, files));
    });
    this.#unsubscribe = files.subscribe((event) => {
      if (event.kind === 'edit') {
        if (files.paths.isManifest(event.path)) {
          this.client.notification('workspace/didChangeWatchedFiles', {
            changes: [{ uri: files.paths.resolveUri(event.path), type: 2 }]
          });
        }

        return;
      }

      if (event.kind !== 'files') return;
      this.client.notification('workspace/didChangeWatchedFiles', {
        changes: event.changes.map(({ path, kind }) => ({
          uri: files.paths.resolveUri(path),
          type: FILE_CHANGE_TYPES[kind]
        }))
      });
    });
  }

  close(): void {
    this.#isInactive = true;
    this.#unsubscribe();
    this.client.disconnect();
    void this.#host.then((host) => host.close());
  }
}
