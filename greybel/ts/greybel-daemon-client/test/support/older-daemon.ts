import { type ChildProcess, spawn } from 'node:child_process';
import { once } from 'node:events';
import { mkdirSync, renameSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

import { onTestFinished } from 'vitest';

import type { DaemonAccess, DaemonCommand, UpdateResult } from '../../src/index.js';
import { ClientToolchain, DaemonHost, ToolchainStore } from '../../src/index.js';
import {
  TOOLCHAIN_VERSION,
  copyExample,
  createDaemonCommand,
  createToolchainStore,
  createUnusedPortAccess
} from './daemon.js';

/** A daemon whose duplex core is a major version behind, in a toolchain store that also has the current version. */
export class OlderDaemon {
  static readonly VERSION = '0.0.0';

  private constructor(
    readonly access: DaemonAccess,
    readonly process: ChildProcess,
    readonly toolchain: ClientToolchain
  ) {}

  static async start(): Promise<OlderDaemon> {
    const access = await createUnusedPortAccess();
    const toolchain = new ClientToolchain(new ToolchainStore(createToolchainStore()), OlderDaemon.VERSION);
    const folder = toolchain.store.resolveFolder(OlderDaemon.VERSION);

    mkdirSync(folder);
    for (const program of ['greybel', 'greybel-daemon']) copyExample('older-daemon', join(folder, program));

    const child = spawn(
      toolchain.resolveProgramPath('greybel-daemon'),
      ['--port', String(access.port), '--token-file', access.tokenFile],
      { stdio: ['ignore', 'pipe', 'inherit'] }
    );

    onTestFinished(() => void child.kill());
    await once(child.stdout, 'data');

    return new OlderDaemon(access, child, toolchain);
  }

  createCommand(): DaemonCommand {
    return createDaemonCommand(this.toolchain.store.folder);
  }

  async update(version: string, force = false): Promise<UpdateResult> {
    const updater = await DaemonHost.openUpdater(this.access);

    try {
      return await updater.update(version, `^${version}`, force);
    } finally {
      updater.close();
    }
  }

  findRefusal(version = TOOLCHAIN_VERSION): Promise<unknown> {
    return this.update(version).catch((error: unknown) => error);
  }

  addTask(): void {
    writeFileSync(join(this.toolchain.store.resolveFolder(OlderDaemon.VERSION), 'running-task'), '');
  }

  removePrograms(): void {
    for (const program of ['greybel', 'greybel-daemon']) {
      const path = this.toolchain.resolveProgramPath(program);

      // Windows refuses to remove a running program but can rename it.
      renameSync(path, `${path}.removed`);
    }
  }
}
