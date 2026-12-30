import type { Plugin, UserConfig } from 'vite';

import { CrateBuilder, type CrateBuild, type WasmOptions } from './crate-builder.ts';
import { WASM_KEY } from './worker.ts';

export type { Optimization, WasmOptions } from './crate-builder.ts';

const CRATES = 'crates/';
const PAGE_CRATES = 'page-crates/';

const CRATE_ID = '\0wasm-host:crate:';
const PAGE_CRATE_ID = '\0wasm-host:page-crate:';
const WORKER_ID = '\0wasm-host:worker:';

export interface WorkerOptions extends WasmOptions {
  readonly crate: string;

  readonly outDir: string;

  readonly fileName?: string;
}

function createCrateModuleSource({ script }: CrateBuild): string {
  const glue = JSON.stringify(script);

  return [
    `import * as glue from ${glue};`,
    'const eventQueue = [];',
    'let instantiationActive = false;',
    'let replayEvent;',
    'function receive(event) {',
    '  if (event === replayEvent) return;',
    `  const source = event.data?.[${JSON.stringify(WASM_KEY)}];`,
    '  if (source === undefined) {',
    '    event.stopImmediatePropagation();',
    '    eventQueue.push(event);',
    '    return;',
    '  }',
    '  if (instantiationActive) return;',
    '  instantiationActive = true;',
    '  glue.default({ module_or_path: source }).then(replay);',
    '}',
    '// A message can add the listener of the next one in a promise callback, so each gets its own task.',
    'async function replay() {',
    '  while (eventQueue.length > 0) {',
    '    const { data, ports } = eventQueue.shift();',
    "    replayEvent = new MessageEvent('message', { data, ports: [...ports] });",
    '    self.dispatchEvent(replayEvent);',
    '    await new Promise((resolve) => setTimeout(resolve));',
    '  }',
    "  self.removeEventListener('message', receive);",
    '}',
    "self.addEventListener('message', receive);",
    `export * from ${glue};`,
    `export { default } from ${glue};`,
    ''
  ].join('\n');
}

/** A crate a page calls on its own thread: the glue as it is, for the page to initialize with its wasm. */
function createPageCrateModuleSource({ script }: CrateBuild): string {
  const glue = JSON.stringify(script);

  return [`export * from ${glue};`, `export { default } from ${glue};`, ''].join('\n');
}

/**
 * `crates/<crate>` is a crate for a worker, which waits for the wasm `serveWasm` posts to it; `page-crates/<crate>`
 * one for a page's own thread, whose default export initializes it.
 */
export function createWasmCratePlugin(options: WasmOptions): Plugin {
  const builder = new CrateBuilder(options);

  return {
    name: 'wasm-host:crate',
    resolveId(id) {
      if (id.startsWith(CRATES)) return CRATE_ID + id.slice(CRATES.length);
      if (id.startsWith(PAGE_CRATES)) return PAGE_CRATE_ID + id.slice(PAGE_CRATES.length);
      if (id.startsWith(WORKER_ID)) return id;

      return null;
    },
    async load(id) {
      if (id.startsWith(WORKER_ID)) return `import ${JSON.stringify(CRATES + id.slice(WORKER_ID.length))};\n`;

      const isPage = id.startsWith(PAGE_CRATE_ID);

      if (!isPage && !id.startsWith(CRATE_ID)) return null;

      const crate = id.slice((isPage ? PAGE_CRATE_ID : CRATE_ID).length);
      const build = await builder.build(crate);

      this.emitFile({ type: 'asset', fileName: `${crate}.wasm`, source: build.wasm });

      return {
        code: isPage ? createPageCrateModuleSource(build) : createCrateModuleSource(build),
        map: { mappings: '' }
      };
    }
  };
}

export function createWasmWorkerConfig(options: WorkerOptions): UserConfig {
  return {
    plugins: [createWasmCratePlugin(options)],
    build: {
      outDir: options.outDir,
      target: 'es2022',
      sourcemap: true,
      rollupOptions: {
        input: WORKER_ID + options.crate,
        output: { format: 'iife', entryFileNames: options.fileName ?? 'index.js' }
      }
    }
  };
}
