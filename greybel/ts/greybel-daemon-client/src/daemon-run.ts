import { readFile } from 'node:fs/promises';
import process from 'node:process';

import type { DaemonAccess } from './connection.js';

/** Matches greybel-daemon-server's `DaemonRun`, which the daemon writes to its run lock. */
export class DaemonRun {
  private constructor(
    readonly pid: number,
    readonly toolchain: string,
    readonly toolchainFolder: string | undefined
  ) {}

  /** Node can't check the lock, and a killed daemon's lock file can remain, so the process must be alive. */
  static async find(access: DaemonAccess): Promise<DaemonRun | undefined> {
    const text = await readFile(access.runLockFile, 'utf8').catch(() => undefined);
    const run = text === undefined ? undefined : DaemonRun.parse(text);

    return run !== undefined && DaemonRun.#isAlive(run.pid) ? run : undefined;
  }

  static parse(text: string): DaemonRun | undefined {
    const fields = new Map(
      text.split(/\r?\n/).map((line): [string, string] => {
        const [name = ''] = line.split(' ', 1);

        return [name, line.slice(name.length + 1)];
      })
    );
    const pid = Number(fields.get('pid'));
    const toolchain = fields.get('toolchain');

    if (!Number.isInteger(pid) || pid <= 0 || !toolchain) return undefined;

    return new DaemonRun(pid, toolchain, fields.get('toolchain-folder'));
  }

  static async describeDaemon(access: DaemonAccess): Promise<string> {
    const run = await DaemonRun.find(access);

    return `The Greybel daemon on port ${access.port}${run === undefined ? '' : ` (greybel ${run.toolchain})`}`;
  }

  static #isAlive(pid: number): boolean {
    try {
      process.kill(pid, 0);

      return true;
    } catch (error) {
      return (error as NodeJS.ErrnoException).code === 'EPERM';
    }
  }
}
