import type { WorkerLike } from '@typeport/duplex-client-driver-worker';
import { Uri } from 'vscode';
import { serveWasm } from 'wasm-host/worker';

/** The host posts `{ greybelLaunch }` before the ports, as the web daemon does. */
export interface WorkerFactory {
  start(script: Uri, wasm: Uri): WorkerLike;
}

export class BrowserWorkerFactory implements WorkerFactory {
  start(script: Uri, wasm: Uri): WorkerLike {
    const worker = new Worker(script.toString(true));

    serveWasm(worker, wasm.toString(true));

    return worker;
  }
}

export class WorkerScript {
  readonly #extensionUri: Uri;
  readonly #name: string;
  readonly #factory: WorkerFactory;

  constructor(extensionUri: Uri, name: string, factory: WorkerFactory) {
    this.#extensionUri = extensionUri;
    this.#name = name;
    this.#factory = factory;
  }

  start(): WorkerLike {
    return this.#factory.start(this.#getDistUri(`${this.#name}.js`), this.#getDistUri(`${this.#name}.wasm`));
  }

  #getDistUri(file: string): Uri {
    return Uri.joinPath(this.#extensionUri, 'dist', file);
  }
}
