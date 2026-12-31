import { ClientWorkerDriver, type WorkerLike } from '@typeport/duplex-client-driver-worker';
import { providerWorkerAttachment } from '@typeport/duplex-provider-driver-worker';

import type { Program } from './daemon.client.generated.js';
import { ProgramName } from './program-name.js';
import { DaemonSession } from './session.js';

/** The host then posts `{ greybelLaunch: { task, arguments } }` and the worker's ports. */
export type ProgramWorkerFactory = (program: Program) => WorkerLike | Promise<WorkerLike>;

type LauncherRequest =
  | {
      readonly type: 'launch';
      readonly task: number;
      readonly program: Program;
      readonly arguments: readonly string[];
      readonly channels: Uint32Array;
    }
  | { readonly type: 'connect'; readonly task: number }
  | { readonly type: 'terminate'; readonly task: number };

export class WebDaemon {
  readonly #daemon: WorkerLike;
  readonly #launcher: MessagePort;
  readonly #startWorker: ProgramWorkerFactory;
  readonly #workers = new Map<number, Promise<WorkerLike>>();

  constructor(daemon: WorkerLike, programs: readonly Program[], startWorker: ProgramWorkerFactory) {
    this.#daemon = daemon;
    this.#startWorker = startWorker;

    const { port1, port2 } = new MessageChannel();

    this.#launcher = port1;
    port1.onmessage = (event: MessageEvent<LauncherRequest>) => this.#handle(event.data, [...event.ports]);
    port1.start();
    daemon.postMessage({ greybelLauncher: Uint32Array.from(programs) }, [port2]);
  }

  connect(): Promise<DaemonSession> {
    const { port1, port2 } = new MessageChannel();

    this.#daemon.postMessage(new Uint32Array(), [port2]);

    const owner = ClientWorkerDriver.adopt(port1, { additionalAttachments: [providerWorkerAttachment] });

    return DaemonSession.open(owner, '', "the page's daemon", () => port1.close());
  }

  dispose(): void {
    for (const worker of this.#workers.values()) void worker.then((program) => program.terminate());

    this.#workers.clear();
    this.#launcher.close();
    this.#daemon.terminate();
  }

  #handle(request: LauncherRequest, ports: MessagePort[]): void {
    switch (request.type) {
      case 'launch':
        this.#launch(request.task, request.program, request.arguments, request.channels, ports);
        break;
      case 'connect':
        void this.#workers.get(request.task)?.then((worker) => worker.postMessage(new Uint32Array(), ports));
        break;
      case 'terminate':
        void this.#workers.get(request.task)?.then((worker) => worker.terminate());
        this.#end(request.task);
        break;
    }
  }

  /** Matches `WorkerHost`'s message order. */
  #launch(task: number, program: Program, args: readonly string[], channels: Uint32Array, ports: MessagePort[]): void {
    const worker = Promise.resolve()
      .then(() => this.#startWorker(program))
      .then((programWorker) => {
        programWorker.addEventListener('error', () => {
          programWorker.terminate();
          this.#end(task, `the worker of ${ProgramName.get(program)} failed`);
        });
        programWorker.postMessage({ greybelLaunch: { task, arguments: args } });
        programWorker.postMessage(channels, ports);

        return programWorker;
      });

    this.#workers.set(task, worker);
    worker.catch((error: unknown) => this.#end(task, error instanceof Error ? error.message : String(error)));
  }

  #end(task: number, message?: string): void {
    if (!this.#workers.delete(task) && message === undefined) return;

    this.#launcher.postMessage(message === undefined ? { type: 'end', task } : { type: 'end', task, message });
  }
}
