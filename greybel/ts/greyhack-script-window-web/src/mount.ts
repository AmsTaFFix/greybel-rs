import type { ApplyGuiOps, GuiOp } from 'greybel-io-web';
import type { WasmSource } from 'wasm-host/worker';

import { loadCore } from './core.js';
import type { DisplayList, WindowAction } from './display-list.js';
import { ScriptWindowController, type ScriptWindowOptions } from './script-window.js';

const WASM_FILE = './greyhack-script-window-web.wasm';

export interface MountOptions extends ScriptWindowOptions {
  /** `greyhack-script-window-web.wasm` beside the module by default. */
  readonly wasm?: WasmSource | PromiseLike<WasmSource>;
}

/** Calls are queued until WebAssembly loads. */
export interface ScriptWindowMount {
  /** Rejects when WebAssembly fails to load. */
  readonly ready: Promise<void>;
  /** The IO protocol's ops (the simulator's path). */
  apply(ops: ApplyGuiOps | readonly GuiOp[]): void;
  /** The game's ops: the JSON of `List<GuiOp>` or `GuiOpsClientRpc`'s zipped bytes (the in-game path). */
  applyGame(ops: string | Uint8Array): void;
  perform(action: WindowAction): void;
  close(): void;
  getDisplayList(): DisplayList | undefined;
  getDump(): string;
  /** The open window's `values` as its next event sends them; for a page that sends `close` itself. */
  getValues(): Record<string, string> | undefined;
  dispose(): void;
}

export function mount(element: HTMLElement, options: MountOptions): ScriptWindowMount {
  let controller: ScriptWindowController | undefined;
  let isDisposed = false;
  const queue: ((controller: ScriptWindowController) => void)[] = [];
  const run = (call: (controller: ScriptWindowController) => void): void => {
    if (isDisposed) return;

    if (controller === undefined) {
      queue.push(call);
    } else {
      call(controller);
    }
  };

  const ready = loadCore(options.wasm ?? new URL(WASM_FILE, import.meta.url)).then(({ core, readFontFile }) => {
    if (isDisposed) {
      core.free();

      return;
    }

    controller = new ScriptWindowController(element, core, readFontFile, options);

    for (const call of queue.splice(0)) call(controller);
  });

  return {
    ready,
    apply: (ops) => run((window) => window.apply(ops)),
    applyGame: (ops) => run((window) => window.applyGame(ops)),
    perform: (action) => run((window) => window.perform(action)),
    close: () => run((window) => window.close()),
    getDisplayList: () => controller?.getDisplayList(),
    getDump: () => controller?.getDump() ?? '',
    getValues: () => controller?.getValues(),
    dispose: () => {
      isDisposed = true;
      controller?.dispose();
    }
  };
}
