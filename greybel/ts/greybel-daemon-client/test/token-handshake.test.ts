import { mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { DaemonFailure } from '../src/session.js';
import { TokenHandshake } from '../src/token-handshake.js';
import { PORT, createDenial, createTokenFile } from './support/token.js';

describe('the token handshake', () => {
  it('should open again with the token of a daemon that replaced the previous one', async () => {
    const file = createTokenFile('old\n');
    const tokens: string[] = [];
    const result = await new TokenHandshake(PORT, file).open(
      () => Promise.resolve(undefined),
      (_, token) => {
        tokens.push(token);

        if (token !== 'old') return Promise.resolve(token);

        writeFileSync(file, 'new');

        return Promise.reject(createDenial());
      },
      () => {}
    );

    expect([result, tokens]).toEqual(['new', ['old', 'new']]);
  });

  it('should report a denial once when the token is unchanged', async () => {
    let attempts = 0;
    const failure = await new TokenHandshake(PORT, createTokenFile('same'))
      .open(
        () => Promise.resolve(undefined),
        () => {
          attempts++;

          return Promise.reject(createDenial());
        },
        () => {}
      )
      .catch((error: unknown) => error);

    expect([(failure as DaemonFailure).isDenial, attempts]).toEqual([true, 1]);
  });

  it('should report another program and close the connection when the port has no token file', async () => {
    let isClosed = false;
    const failure = await new TokenHandshake(PORT, '/nonexistent/greybel/daemon.token')
      .open(
        () => Promise.resolve(undefined),
        () => Promise.resolve(undefined),
        () => {
          isClosed = true;
        }
      )
      .catch((error: unknown) => error);

    expect([(failure as DaemonFailure).message, isClosed]).toEqual([
      expect.stringContaining(`port ${PORT} is used by another program`),
      true
    ]);
  });

  it('should report a token file that cannot be read', async () => {
    const folder = mkdtempSync(join(tmpdir(), 'greybel-token-'));
    const failure = await new TokenHandshake(PORT, folder)
      .open(
        () => Promise.resolve(undefined),
        () => Promise.resolve(undefined),
        () => {}
      )
      .catch((error: unknown) => error);

    expect((failure as DaemonFailure).message).toContain('token file');
  });
});
