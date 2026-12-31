import { execFileSync, spawn, type ChildProcessByStdio } from 'node:child_process';
import { join } from 'node:path';
import type { Readable, Writable } from 'node:stream';

import { ClientStreamDriver } from '@typeport/duplex-client-driver-stream';
import { providerStreamAttachment } from '@typeport/duplex-provider-driver-stream';
import { EditorChannel, EditorRouter } from 'greybel-builder';
import { EditorChannel as DocumentsChannel, MemoryEditor } from 'greybel-documents-host-provider';
import { inject } from 'vitest';

const EXAMPLE = 'stdio-builder';

export const BUILD_TIMEOUT = 600_000;

class SilentEditor extends EditorRouter {}

export class StdioBuilder {
  readonly #children: Array<ChildProcessByStdio<Writable, Readable, null>> = [];

  static compile(): void {
    execFileSync('cargo', ['build', '--quiet', '--package', 'greybel-builder', '--example', EXAMPLE], {
      cwd: inject('rust'),
      stdio: 'inherit'
    });
  }

  start(files: Iterable<readonly [string, string]>): EditorChannel {
    const target = process.env.CARGO_TARGET_DIR ?? inject('target');
    const child = spawn(join(target, 'debug', 'examples', EXAMPLE), [], { stdio: ['pipe', 'pipe', 'inherit'] });

    this.#children.push(child);

    const owner = ClientStreamDriver.adoptChild(child, { additionalAttachments: [providerStreamAttachment] });
    const editor = new EditorChannel(owner.transport, { routers: [new SilentEditor()] });

    new DocumentsChannel(owner.transport, { routers: [new MemoryEditor(files)] });
    owner.start();

    return editor;
  }

  stop(): void {
    for (const child of this.#children.splice(0)) child.kill();
  }
}
