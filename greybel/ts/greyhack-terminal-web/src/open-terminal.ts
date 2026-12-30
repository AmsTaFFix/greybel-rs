import { ProviderWorkerDriver, type MessageTarget } from '@typeport/duplex-provider-driver-worker';
import { Transport } from '@typeport/duplex-transport';
import { serveWasm, type WasmSource } from 'wasm-host/worker';

import { TerminalPage } from './terminal-page.js';
import TerminalWorker from './worker.ts?worker&inline';

export function openTerminal(
  canvas: HTMLCanvasElement,
  program: MessageTarget | Transport,
  wasm: WasmSource | PromiseLike<WasmSource>
): TerminalPage {
  const worker = new TerminalWorker();

  serveWasm(worker, wasm);

  if (program instanceof Transport) return new TerminalPage(canvas, worker, program);

  const owner = ProviderWorkerDriver.adopt(program);
  const page = new TerminalPage(canvas, worker, owner.transport);

  owner.start();

  return page;
}
