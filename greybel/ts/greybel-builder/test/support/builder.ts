import { spawn, type ChildProcessByStdio } from 'node:child_process';
import { join } from 'node:path';
import type { Readable, Writable } from 'node:stream';

import { ClientStreamDriver } from '@typeport/duplex-client-driver-stream';
import { providerStreamAttachment } from '@typeport/duplex-provider-driver-stream';
import { EditorChannel as DocumentsChannel, MemoryEditor } from 'greybel-documents-host-provider';
import { inject } from 'vitest';

import { EditorChannel, EditorRouter, TranspileSettings, type TranspileMode } from '../../src/index.js';

export const EXAMPLE = 'stdio-builder';

export const BUILD_TIMEOUT = 600_000;

export const MAIN = 'file:///project/main.src';

export const LIBRARY = 'file:///project/lib.src';

export type Child = ChildProcessByStdio<Writable, Readable, null>;

class SilentEditor extends EditorRouter {}

export function createSettings(mode: TranspileMode): TranspileSettings {
  return new TranspileSettings({ mode, obfuscation: false, strictMode: false, variables: {}, nameExclusions: [] });
}

export const children: Child[] = [];

export function getBinaryPath(): string {
  const target = process.env.CARGO_TARGET_DIR ?? inject('target');

  return join(target, 'debug', 'examples', EXAMPLE);
}

export function start(files: Array<[string, string]>): EditorChannel {
  const child = spawn(getBinaryPath(), [], { stdio: ['pipe', 'pipe', 'inherit'] });

  children.push(child);

  const owner = ClientStreamDriver.adoptChild(child, { additionalAttachments: [providerStreamAttachment] });
  const editor = new EditorChannel(owner.transport, { routers: [new SilentEditor()] });

  new DocumentsChannel(owner.transport, { routers: [new MemoryEditor(files)] });
  owner.start();

  return editor;
}
