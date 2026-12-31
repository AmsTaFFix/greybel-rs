import { mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { DaemonFailure } from '../../src/session.js';

export const PORT = 41799;

export const createDenial = () => new DaemonFailure('the daemon refused the token', false, true);

export function createTokenFile(token: string): string {
  const file = join(mkdtempSync(join(tmpdir(), 'greybel-token-')), 'daemon.token');

  writeFileSync(file, token);

  return file;
}
