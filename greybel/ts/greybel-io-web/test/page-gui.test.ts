import { describe, expect, it, onTestFinished } from 'vitest';

import { ClientWorkerDriver } from '@typeport/duplex-client-driver-worker';
import { ProviderWorkerDriver } from '@typeport/duplex-provider-driver-worker';
import { BinaryWriter } from '@typeport/typecast-binary';

import { CensorMode, GuiEventKind, GuiOp, PageChannel, PageGui, type GuiBatch } from '../src/index.js';
import * as programProtocol from '../src/io.client.generated.js';
import { fixtures, read } from './support/protocol.js';

interface Connection {
  gui: PageGui;
  program: programProtocol.ProgramChannel;
  batches: GuiBatch[];
  events: programProtocol.GuiEvent[];
}

function connect(): Connection {
  const { port1, port2 } = new MessageChannel();
  const pageOwner = ProviderWorkerDriver.adopt(port1);
  const programOwner = ClientWorkerDriver.adopt(port2);
  const page = new PageChannel(pageOwner.transport, { healthCheck: false });
  const program = new programProtocol.ProgramChannel(programOwner.transport, { healthCheck: false });
  const batches: GuiBatch[] = [];
  const events: programProtocol.GuiEvent[] = [];
  const gui = new PageGui(page, (batch) => batches.push(batch));

  onTestFinished(() => {
    port1.close();
    port2.close();
  });
  page.use(gui);
  program.use(
    new (class extends programProtocol.ProgramRouter {
      override handleGuiEvent(message: programProtocol.GuiEvent): void {
        events.push(message);
      }
    })()
  );
  pageOwner.start();
  programOwner.start();

  return { gui, program, batches, events };
}

function toHex(write: (writer: BinaryWriter) => void): string {
  const writer = new BinaryWriter();

  write(writer);

  return Array.from(writer.copyBytes(), (byte) => byte.toString(16).padStart(2, '0')).join('');
}

async function waitFor<T>(items: T[], count: number): Promise<void> {
  for (let attempt = 0; attempt < 100 && items.length < count; attempt += 1) {
    await new Promise((resolve) => setTimeout(resolve, 5));
  }
}

describe('PageGui', () => {
  it('should read the window messages of the fixture', () => {
    const ops = read(programProtocol.ApplyGuiOps, fixtures.applyGuiOps);
    const event = read(programProtocol.GuiEvent, fixtures.guiEvent);

    expect(ops.ops.map((op) => op.constructor)).toEqual([
      GuiOp.CreateWindow,
      GuiOp.AddWidget,
      GuiOp.SetWidget,
      GuiOp.ShowWindow,
      GuiOp.RemoveWidget,
      GuiOp.CloseWindow
    ]);
    expect(ops.censor).toEqual([CensorMode.Ip, CensorMode.Bank]);
    expect(event.window).toBe(1);
    expect(event.id).toBe('user');
    expect(event.kind).toBe(GuiEventKind.Submit);
    expect(event.values).toEqual({ cb: '1', user: 'bob' });
  });

  it('should lay out an event as the fixture', () => {
    const event = new programProtocol.GuiEvent({
      window: 1,
      id: 'user',
      kind: GuiEventKind.Submit,
      values: { cb: '1', user: 'bob' }
    });

    expect(toHex((writer) => event.write(writer))).toBe(fixtures.guiEvent);
  });

  it('should show each flush of the program with its streaming modes', async () => {
    const { program, batches } = connect();
    const ops = read(programProtocol.ApplyGuiOps, fixtures.applyGuiOps);

    program.send(ops);
    program.send(new programProtocol.ApplyGuiOps({ ops: [new GuiOp.ShowWindow({ window: 2 })] }));
    await waitFor(batches, 2);

    expect(batches.map((batch) => [batch.ops.length, batch.censor])).toEqual([
      [6, [CensorMode.Ip, CensorMode.Bank]],
      [1, []]
    ]);
    expect(batches[1]?.ops[0]).toBeInstanceOf(GuiOp.ShowWindow);
  });

  it('should send the events of the page to the program', async () => {
    const { gui, events } = connect();

    gui.sendEvent({ window: 1, id: 'ok', kind: GuiEventKind.Click, values: { name: 'bob' } });
    gui.sendEvent({ window: 1, kind: GuiEventKind.Close, values: {} });
    await waitFor(events, 2);

    expect(events.map((event) => [event.window, event.id, event.kind, event.values])).toEqual([
      [1, 'ok', GuiEventKind.Click, { name: 'bob' }],
      [1, undefined, GuiEventKind.Close, {}]
    ]);
  });
});
