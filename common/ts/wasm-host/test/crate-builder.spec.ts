import { join } from 'node:path';

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { CrateBuilder } from '../src/crate-builder.ts';
import { WasmBuildFolder } from './support/wasm-build-folder.ts';

describe('CrateBuilder with WASM_PREBUILT', () => {
  let builds: WasmBuildFolder;

  beforeEach(async () => {
    builds = await WasmBuildFolder.create();
    vi.stubEnv('WASM_PREBUILT', builds.path);
  });

  afterEach(async () => {
    vi.unstubAllEnvs();
    await builds.remove();
  });

  it('should read the optimized release build instead of compiling', async () => {
    const options = builds.createOptions({ optimization: 'speed' });
    const outDir = await builds.write(options, 'optimized.wasm');

    const build = await new CrateBuilder(options).build(WasmBuildFolder.CRATE);

    expect(build.script).toBe(join(outDir, 'index.js'));
    expect([...build.wasm]).toEqual([0, 97, 115, 109]);
  });

  it("should read a test build's unoptimized WebAssembly", async () => {
    const options = builds.createOptions({ test: true });

    await builds.write(options, 'index_bg.wasm');

    const build = await new CrateBuilder(options).build(WasmBuildFolder.CRATE);

    expect([...build.wasm]).toEqual([0, 97, 115, 109]);
  });

  it('should reject a crate without a build of its profile', async () => {
    await builds.write(builds.createOptions({ test: true }), 'index_bg.wasm');

    await expect(new CrateBuilder(builds.createOptions()).build(WasmBuildFolder.CRATE)).rejects.toThrow(
      /WASM_PREBUILT has no release build of example-web/
    );
  });

  it('should reject a build with other settings', async () => {
    await builds.write(builds.createOptions({ optimization: 'size' }), 'optimized.wasm');

    await expect(
      new CrateBuilder(builds.createOptions({ optimization: 'speed' })).build(WasmBuildFolder.CRATE)
    ).rejects.toThrow(/has other settings/);
  });
});
