import { spawn, type ChildProcessByStdio } from 'node:child_process';
import { join } from 'node:path';
import type { Readable, Writable } from 'node:stream';

import { ClientStreamDriver } from '@typeport/duplex-client-driver-stream';
import { inject } from 'vitest';

import { TerminalChannel } from '../../src/index.js';

export const BUILD_TIMEOUT = 600_000;

export const EXAMPLE = 'stdio-renderer';

export const processes: ChildProcessByStdio<Writable, Readable, null>[] = [];

export function start(): TerminalChannel {
  const target = process.env.CARGO_TARGET_DIR ?? inject('target');
  const child = spawn(join(target, 'debug', 'examples', EXAMPLE), [], { stdio: ['pipe', 'pipe', 'inherit'] });

  processes.push(child);

  const owner = ClientStreamDriver.adoptChild(child);
  const terminal = new TerminalChannel(owner.transport);

  owner.start();

  return terminal;
}
