import {
  type DaemonSession,
  Program,
  type RelayChannel,
  type ServiceUse,
  StartTask,
  TaskKind,
  WebDaemon
} from 'greybel-daemon-client/web';
import builderScript from 'greybel-builder-web/dist/index.js?url';
import builderWasm from 'greybel-builder-web/dist/greybel-builder-web.wasm?url';
import daemonScript from 'greybel-daemon-web/dist/index.js?url';
import daemonWasm from 'greybel-daemon-web/dist/greybel-daemon-web.wasm?url';
import runtimeScript from 'greybel-runtime-web/dist/index.js?url';
import runtimeWasm from 'greybel-runtime-web/dist/greybel-runtime-web.wasm?url';
import worldScript from 'greyhack-world-operations-web/dist/index.js?url';
import worldWasm from 'greyhack-world-operations-web/dist/greyhack-world-operations-web.wasm?url';

import type { WasmLoader, WasmPart } from './wasm.js';

interface ProgramModule {
  readonly part: WasmPart;
  readonly script: string;
  readonly wasm: string;
}

const PROGRAMS: ReadonlyMap<Program, ProgramModule> = new Map([
  [Program.Runtime, { part: 'runtime', script: runtimeScript, wasm: runtimeWasm }],
  [Program.Builder, { part: 'transformer', script: builderScript, wasm: builderWasm }],
  [Program.WorldServer, { part: 'world', script: worldScript, wasm: worldWasm }]
]);

export interface ProgramTask {
  readonly program: Program.Runtime | Program.Builder;
  readonly kind: TaskKind;
  readonly title: string;
  readonly relays: readonly RelayChannel[];
  readonly services?: readonly ServiceUse[];
}

export class PageDaemon {
  readonly #daemon: Promise<WebDaemon>;

  /** Each task can start once its own module compiles. */
  constructor(wasm: WasmLoader) {
    for (const { part, wasm: url } of PROGRAMS.values()) void wasm.load(part, url);

    this.#daemon = wasm.startWorker('daemon', daemonScript, daemonWasm).then(
      (worker) =>
        new WebDaemon(worker, [...PROGRAMS.keys()], (program) => {
          const { part, script, wasm: url } = PROGRAMS.get(program)!;

          return wasm.startWorker(part, new URL(script, globalThis.location.href), url);
        })
    );
  }

  async connect(): Promise<DaemonSession> {
    return (await this.#daemon).connect();
  }

  async start(task: ProgramTask): Promise<DaemonSession> {
    const session = await this.connect();

    try {
      await session.channel.send(
        new StartTask({
          program: task.program,
          arguments: [],
          kind: task.kind,
          title: task.title,
          detached: false,
          services: [...(task.services ?? [])],
          relays: [...task.relays]
        })
      );
    } catch (error) {
      session.close();

      throw error;
    }

    return session;
  }
}
