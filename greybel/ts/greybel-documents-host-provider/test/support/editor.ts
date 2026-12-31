import { onTestFinished } from 'vitest';
import { ClientWorkerDriver } from '@typeport/duplex-client-driver-worker';
import { ProviderWorkerDriver } from '@typeport/duplex-provider-driver-worker';

import { EditorChannel, MemoryEditor } from '../../src/index.js';
import { ServerChannel } from '../documents.client.generated.js';

export const FILES: Array<[string, string]> = [
  ['file:///work/main.src', 'print 1'],
  ['file:///work/lib/a.src', 'a = 1'],
  ['file:///work/notes.txt', 'notes']
];

export function connect(files: Array<[string, string]>): ServerChannel {
  const { port1, port2 } = new MessageChannel();
  const editor = ProviderWorkerDriver.adopt(port1);
  const server = ClientWorkerDriver.adopt(port2);

  onTestFinished(() => {
    port1.close();
    port2.close();
  });
  new EditorChannel(editor.transport, { healthCheck: false, routers: [new MemoryEditor(files)] });

  const channel = new ServerChannel(server.transport, { healthCheck: false });

  editor.start();
  server.start();

  return channel;
}
