import { spawn } from 'node:child_process';
import { stat } from 'node:fs/promises';
import { join } from 'node:path';
import process from 'node:process';

import { DataManager } from './connection.js';
import { ProgramBlock } from './program-block.js';

export class ToolchainStore {
  static readonly DOWNLOADS = '.downloads';

  constructor(
    readonly folder: string,
    readonly platform: NodeJS.Platform = process.platform
  ) {}

  static createForCurrentUser(): ToolchainStore {
    return new ToolchainStore(DataManager.createForCurrentUser().toolchainsFolder);
  }

  resolveFolder(version: string): string {
    return join(this.folder, ...version.split('/'));
  }

  resolveProgramPath(version: string, name: string): string {
    return join(this.resolveFolder(version), this.#createFileName(name));
  }

  get downloadsFolder(): string {
    return join(this.folder, ToolchainStore.DOWNLOADS);
  }

  /** Concurrent downloads require distinct paths. */
  createDownloadPath(name: string): string {
    return join(this.downloadsFolder, this.#createFileName(`${name}-${process.pid}-${crypto.randomUUID()}`));
  }

  #createFileName(name: string): string {
    return this.platform === 'win32' ? `${name}.exe` : name;
  }
}

export class ClientToolchain {
  static readonly PROBE_TIMEOUT_MS = 10_000;

  constructor(
    readonly store: ToolchainStore,
    readonly version: string
  ) {}

  get folder(): string {
    return this.store.resolveFolder(this.version);
  }

  resolveProgramPath(name: string): string {
    return this.store.resolveProgramPath(this.version, name);
  }

  async hasPrograms(names: readonly string[]): Promise<boolean> {
    const presence = await Promise.all(
      names.map((name) =>
        stat(this.resolveProgramPath(name)).then(
          (stats) => stats.isFile(),
          () => false
        )
      )
    );

    return presence.every(Boolean);
  }

  /** Android app folders, noexec mounts and macOS quarantine can prevent daemon execution. */
  async probe(timeoutMs = ClientToolchain.PROBE_TIMEOUT_MS): Promise<void> {
    const program = this.resolveProgramPath('greybel-daemon');
    const startTime = Date.now();
    const result = await new Promise<ProbeResult>((resolve) => {
      try {
        const child = spawn(program, ['--version'], { stdio: 'ignore', windowsHide: true });
        const timer = setTimeout(() => {
          child.kill();
          resolve({ kind: 'timeout' });
        }, timeoutMs);

        child.once('error', (error) => {
          clearTimeout(timer);
          resolve({ kind: 'error', error });
        });
        child.once('exit', (code, signal) => {
          clearTimeout(timer);
          resolve({ kind: 'exit', code, signal });
        });
      } catch (error) {
        // Node throws the spawn errors it can't name, such as Windows refusing to start the program.
        resolve({ kind: 'error', error });
      }
    });

    switch (result.kind) {
      case 'error':
        throw new Error(await ProgramBlock.explainSpawnError(program, result.error));
      case 'exit':
        if (result.code === 0) return;

        throw new Error(
          (await ProgramBlock.explainEnd(program, result.signal, Date.now() - startTime)) ??
            `greybel-daemon --version ${result.signal === null ? `exited with code ${result.code}` : `ended by ${result.signal}`}`
        );
      case 'timeout':
        throw new Error(
          (await ProgramBlock.explainUnresponsiveness(program, timeoutMs)) ??
            `greybel-daemon --version didn't exit within ${Math.round(timeoutMs / 1000)} s`
        );
    }
  }
}

type ProbeResult =
  | { readonly kind: 'timeout' }
  | { readonly kind: 'error'; readonly error: unknown }
  | { readonly kind: 'exit'; readonly code: number | null; readonly signal: NodeJS.Signals | null };
