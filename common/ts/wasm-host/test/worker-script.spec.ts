import { join } from 'node:path';

import { build, mergeConfig, type Rollup } from 'vite';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { createWasmWorkerConfig } from '../src/index.ts';
import { serveWasm } from '../src/worker.ts';
import { WasmBuildFolder } from './support/wasm-build-folder.ts';
import { WorkerScope } from './support/worker-scope.ts';

describe('the worker script', () => {
  let builds: WasmBuildFolder;

  beforeEach(async () => {
    builds = await WasmBuildFolder.create();
    vi.stubEnv('WASM_PREBUILT', builds.path);
  });

  afterEach(async () => {
    vi.unstubAllEnvs();
    await builds.remove();
  });

  async function buildScript(): Promise<string> {
    const options = builds.createOptions({ test: true });

    await builds.write(options, 'index_bg.wasm', WorkerScope.SCRIPT);

    const config = createWasmWorkerConfig({
      ...options,
      crate: WasmBuildFolder.CRATE,
      outDir: join(builds.folder, 'dist')
    });
    const { output } = (await build(
      mergeConfig(config, { configFile: false, logLevel: 'silent', build: { write: false } })
    )) as Rollup.RollupOutput;

    return output[0].code;
  }

  it('should deliver each message once and in order when the first one adds the listener of the next', async () => {
    const scope = new WorkerScope((data, worker) => {
      if (data !== 'first') return;

      worker.postMessage('third');
    });

    scope.run(await buildScript());
    scope.postMessage('first');
    scope.postMessage('second');
    serveWasm(scope, Uint8Array.of(0, 97, 115, 109));

    await vi.waitFor(() => expect(scope.messages).toEqual(['first', 'second', 'third']));
    await new Promise((resolve) => setTimeout(resolve, 20));

    scope.postMessage('fourth');
    expect(scope.messages).toEqual(['first', 'second', 'third', 'fourth']);
  });
});
