import { mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { DaemonAccess } from '../../src/index.js';

/** The lock file of a daemon that no test starts. */
export class RunLock {
  static readonly PORT = 41_999;

  static createAccess(content?: string): DaemonAccess {
    const folder = mkdtempSync(join(tmpdir(), 'greybel-daemon-run-'));

    if (content !== undefined) writeFileSync(join(folder, `${RunLock.PORT}.run.lock`), content);

    return new DaemonAccess(RunLock.PORT, join(folder, `${RunLock.PORT}.token`));
  }

  static describe(pid: number): string {
    return `pid ${pid}\nport ${RunLock.PORT}\ntoolchain 1.0.3\ntoolchain-folder /my store/toolchains\nstarted 1\n`;
  }
}
