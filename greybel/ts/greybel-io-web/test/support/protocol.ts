import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { inject, onTestFinished } from 'vitest';

import { ClientWorkerDriver } from '@typeport/duplex-client-driver-worker';
import { ProviderWorkerDriver } from '@typeport/duplex-provider-driver-worker';
import { BinaryReader } from '@typeport/typecast-binary';

import { Echo, Key, KeyboardInput, PageChannel, PageRouter, ReadKey, ReadLine } from '../../src/index.js';
import * as programProtocol from '../../src/io.client.generated.js';
import { RecordedPage } from './recorded-page.js';

interface FixtureSet {
  output: string;
  readLine: string;
  readKey: string;
  line: string;
  applyGuiOps: string;
  guiEvent: string;
  keys: Record<string, string>;
}

export const fixtures = JSON.parse(
  readFileSync(join(inject('rust'), 'greybel-io-web/tests/fixtures/messages.json'), 'utf8')
) as FixtureSet;

export function read<T>(layout: { read(reader: BinaryReader): T }, hex: string): T {
  const reader = new BinaryReader(Uint8Array.from(hex.match(/../g) ?? [], (byte) => Number.parseInt(byte, 16)));
  const value = layout.read(reader);

  reader.verifyEnd();

  return value;
}

export const messages = {
  output: read(programProtocol.OutputBatch, fixtures.output),
  readLine: read(programProtocol.ReadLine, fixtures.readLine),
  readKey: read(programProtocol.ReadKey, fixtures.readKey),
  line: read({ read: (reader) => reader.readString() }, fixtures.line)
};

export const keys = Object.fromEntries(Object.entries(fixtures.keys).map(([name, key]) => [name, read(Key, key)]));

export function connect(...routers: PageRouter[]): programProtocol.ProgramChannel {
  const { port1, port2 } = new MessageChannel();
  const page = ProviderWorkerDriver.adopt(port1);
  const program = ClientWorkerDriver.adopt(port2);

  onTestFinished(() => {
    port1.close();
    port2.close();
  });
  new PageChannel(page.transport, { healthCheck: false, routers });

  const channel = new programProtocol.ProgramChannel(program.transport, { healthCheck: false });

  page.start();
  program.start();

  return channel;
}

export function createKeydownEvent(key: string, code = key): Event {
  return Object.assign(new Event('keydown', { cancelable: true }), { key, code });
}

export function createRenderObserver(lines: string[]): {
  render: (lines: readonly string[]) => void;
  shownPromise: Promise<void>;
} {
  let resolve!: () => void;
  const shownPromise = new Promise<void>((resolvePromise) => (resolve = resolvePromise));
  const render = (shownLines: readonly string[]) => {
    if (JSON.stringify(shownLines) !== JSON.stringify(lines)) return;
    resolve();
  };

  return { render, shownPromise };
}

export class FixtureInputRouter extends PageRouter {
  override handleReadLine(request: ReadLine): string {
    return request.prompt === 'password: ' && request.echo === Echo.Masked ? messages.line : '';
  }

  override handleReadKey(): Key {
    return keys.up!;
  }
}

export const PASSWORD_KEYS = ['h', 'x', 'Backspace', 'i', 'Shift', 'Enter'];

export function typeKeys(keyboard: EventTarget, keys: string[]): void {
  for (const key of keys) {
    keyboard.dispatchEvent(createKeydownEvent(key, key === 'Shift' ? 'ShiftLeft' : key));
  }
}

export function createPasswordFixture() {
  const keyboard = new EventTarget();
  const promptRender = createRenderObserver(['password: ']);
  const maskedRender = createRenderObserver(['password: **', '']);
  const program = connect(
    new RecordedPage((lines) => {
      promptRender.render(lines);
      maskedRender.render(lines);
    }),
    new KeyboardInput(keyboard)
  );

  return { keyboard, program, promptRender, maskedRender };
}

export async function requestPassword() {
  const { keyboard, program, promptRender, maskedRender } = createPasswordFixture();
  const line = program.send(new programProtocol.ReadLine({ prompt: 'password: ', echo: Echo.Masked }));

  await promptRender.shownPromise;

  return { keyboard, line, maskedRender };
}
