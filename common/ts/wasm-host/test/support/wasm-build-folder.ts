import { mkdir, mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

import { createBuildProfile, type WasmOptions } from '../../src/crate-builder.ts';

export class WasmBuildFolder {
  static readonly CRATE = 'example-web';

  readonly folder: string;

  private constructor(folder: string) {
    this.folder = folder;
  }

  static async create(): Promise<WasmBuildFolder> {
    return new WasmBuildFolder(await mkdtemp(join(tmpdir(), 'wasm-host-')));
  }

  get path(): string {
    return join(this.folder, 'prebuilt');
  }

  // The nonexistent crate and target paths make compilation fail.
  createOptions(options: Partial<WasmOptions> = {}): WasmOptions {
    return {
      crates: pathToFileURL(join(this.folder, 'missing-crates/')),
      target: pathToFileURL(join(this.folder, 'missing-target/')),
      test: false,
      ...options
    };
  }

  async write(options: WasmOptions, wasmName: string, script = 'export default function init() {}\n'): Promise<string> {
    const profile = createBuildProfile(options);
    const outDir = join(this.path, profile.output, WasmBuildFolder.CRATE);

    await mkdir(outDir, { recursive: true });
    await writeFile(join(outDir, 'profile.json'), JSON.stringify(profile));
    await writeFile(join(outDir, 'index.js'), script);
    await writeFile(join(outDir, wasmName), Uint8Array.of(0, 97, 115, 109));

    return outDir;
  }

  async remove(): Promise<void> {
    await rm(this.folder, { recursive: true, force: true });
  }
}
