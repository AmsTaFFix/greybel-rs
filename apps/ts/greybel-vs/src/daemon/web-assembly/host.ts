import { Program, WebDaemon } from 'greybel-daemon-client/web';
import type { Disposable, Uri } from 'vscode';

import { ProgramDispatcher } from '../dispatcher';
import { WorldService } from '../world';
import { type WorkerFactory, WorkerScript } from './worker';

const PROGRAM_SCRIPTS: ReadonlyMap<Program, string> = new Map([
  [Program.Runtime, 'runtime-web'],
  [Program.Builder, 'builder-web'],
  [Program.WorldServer, 'world-web']
]);

export class WebAssemblyDaemon implements Disposable {
  readonly dispatcher: ProgramDispatcher;
  readonly #daemon: WebDaemon;

  constructor(extensionUri: Uri, workers: WorkerFactory) {
    const connect = () => this.#daemon.connect();

    this.#daemon = new WebDaemon(
      new WorkerScript(extensionUri, 'daemon-web', workers).start(),
      [...PROGRAM_SCRIPTS.keys()],
      (program) => new WorkerScript(extensionUri, PROGRAM_SCRIPTS.get(program)!, workers).start()
    );
    this.dispatcher = new ProgramDispatcher(connect, {}, WorldService.createWebAssembly(connect));
  }

  dispose(): void {
    this.#daemon.dispose();
  }
}
