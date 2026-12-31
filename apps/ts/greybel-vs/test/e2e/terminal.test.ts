import * as assert from 'assert';
import { GameFrame, Key, Output, OutputBatch, type PageChannel, TerminalUpdate } from 'greybel-io-web';
import { Exit } from 'greybel-runtime';
import type { TerminalChannel } from 'greyhack-terminal-text';
import * as vscode from 'vscode';

import commands from '../../../../../greybel/rs/greybel-terminal-extension/tests/fixtures/commands.json';
import { TerminalPage } from '../../src/runtime/terminal-page';
import type { RunWindowFactory } from '../../src/script-window/run-window-manager';
import { TerminalRecorder } from './support/terminal';
import { TIMEOUT, fixture } from './support/workspace';

function getBatchLine(name: string): string {
  const batch = commands.batches.find((candidate) => candidate.name === name);

  assert.ok(batch, name);

  return batch.line;
}

const UNKNOWN_SCENE_ERROR = 'terminal extension: command 0 (show): there is no scene';

describe("the program's terminal", function () {
  this.timeout(TIMEOUT);

  let terminal: TerminalRecorder;

  beforeEach(async () => {
    terminal = await TerminalRecorder.start();
  });

  afterEach(() => {
    terminal.dispose();
  });

  it('should show rich text as the runtime renders it, in the order it was printed', async () => {
    terminal.page.handleOutputBatch(
      new OutputBatch({
        entries: [
          new Output.Print({ text: '<color=#FF0000>red</color>', newLine: true, replace: false }),
          new Output.Print({ text: '<b>bold</b>', newLine: true, replace: false })
        ]
      })
    );
    terminal.page.printError('failure');

    await terminal.awaitOutput('failure');
    assert.strictEqual(
      terminal.output.join(''),
      '\x1b[38;2;255;0;0mred\x1b[0m\r\n\x1b[1mbold\x1b[0m\r\n\x1b[31mfailure\x1b[0m\r\n'
    );
  });

  it('should drop the output a terminal has queued once a new session replaces it', async function () {
    // Only Node reports unhandled rejections.
    if (vscode.env.uiKind === vscode.UIKind.Web) this.skip();

    const rejections: unknown[] = [];
    const recordRejection = (reason: unknown) => rejections.push(reason);
    let closeChannel!: (error: Error) => void;
    const response = new Promise<never>((_resolve, reject) => {
      closeChannel = reject;
    });
    const channel = { send: () => response } as unknown as TerminalChannel;
    const page = { use: () => page } as unknown as PageChannel;
    const preview = { show: () => undefined };
    const windows = {
      createRun: () => ({ apply: () => undefined, end: () => undefined })
    } as unknown as RunWindowFactory;
    const previousPage = new TerminalPage(channel, page, preview, windows);

    process.on('unhandledRejection', recordRejection);

    try {
      previousPage.handleOutputBatch(
        new OutputBatch({ entries: [new Output.Print({ text: 'late', newLine: true, replace: false })] })
      );
      previousPage.printError('late failure');

      const nextPage = new TerminalPage(channel, page, preview, windows);

      closeChannel(new Error('the channel closed'));
      await new Promise((resolve) => setTimeout(resolve, 100));
      nextPage.terminal.dispose();
    } finally {
      process.off('unhandledRejection', recordRejection);
    }

    assert.deepStrictEqual(rejections, []);
  });

  it('should count the terminal updates that output batches end, as the job reports them', async () => {
    terminal.page.handleOutputBatch(
      new OutputBatch({ entries: [new Output.Print({ text: 'first', newLine: true, replace: false })] })
    );
    terminal.page.handleOutputBatch(
      new OutputBatch({
        entries: [new Output.Print({ text: 'second', newLine: true, replace: false })],
        update: new TerminalUpdate({ gameFrame: new GameFrame({ timeMicroseconds: 1_000n }) })
      })
    );

    await terminal.awaitOutput('second');
    assert.strictEqual(terminal.page.updateCount, 1);
  });

  it('should execute terminal extension commands without writing their lines as text', async () => {
    terminal.page.handleOutputBatch(
      new OutputBatch({ entries: [new Output.Print({ text: 'one\ntwo', newLine: true, replace: false })] })
    );
    terminal.page.handleOutputBatch(
      new OutputBatch({
        entries: [
          new Output.Print({
            text: `${getBatchLine('an empty scene')}\n${getBatchLine('replace the last line with done')}`,
            newLine: true,
            replace: false
          })
        ]
      })
    );

    await terminal.awaitOutput('done');

    const output = terminal.output.join('');

    assert.ok(!output.includes('\x1b]gb;'), JSON.stringify(output));
    assert.ok(output.endsWith('one\r\ndone\r\n'), JSON.stringify(output));
  });

  it('should show a failing terminal extension command as its error line, once', async () => {
    terminal.page.handleOutputBatch(
      new OutputBatch({
        entries: [
          new Output.Print({
            text: `before\n${getBatchLine('a show')}\nafter`,
            newLine: true,
            replace: false
          })
        ]
      })
    );

    await terminal.awaitOutput('after');

    const output = terminal.output.join('');

    assert.ok(!output.includes('\x1b]gb;'), JSON.stringify(output));
    assert.strictEqual(output.split(UNKNOWN_SCENE_ERROR).length, 2, JSON.stringify(output));
    assert.ok(output.endsWith(`before\r\n${UNKNOWN_SCENE_ERROR}\r\nafter\r\n`), JSON.stringify(output));
  });

  it('should poll the latest key typed into the terminal since the previous poll, without a queue', async () => {
    assert.strictEqual(terminal.page.handlePollKey().key, undefined);

    await terminal.type('abc');

    assert.deepStrictEqual(terminal.page.handlePollKey().key, new Key.Char({ value: 'c' }));
    assert.strictEqual(terminal.page.handlePollKey().key, undefined);
  });

  it('should poll an arrow key typed several times between polls as that arrow key', async () => {
    terminal.page.handlePollKey();

    await terminal.type('\x1b[A\x1b[A\x1b[A');

    assert.deepStrictEqual(terminal.page.handlePollKey().key, new Key.Up());
  });

  it("should give a running program's poll_input the latest key typed into VS Code's terminal", async () => {
    const exit = terminal.run(fixture('keys/poll.src'));

    await terminal.awaitOutput('polling');
    await terminal.type('abc');
    await terminal.awaitOutput('key 1: c');
    await terminal.type('\x1b[A\x1b[A');
    await terminal.awaitOutput('key 2: UpArrow');

    assert.ok((await exit) instanceof Exit.Completion, String(await exit));
  });

  it("should keep a key active in a running program while VS Code's terminal repeats it", async () => {
    // Above the 400 ms repeat delay of sendRepeats plus up to 300 ms between snapshots, so a key that stays down has
    // no break before its first repeat reaches the program.
    const exit = terminal.run(fixture('keys/active.src'), '{ "run": { "keyReleaseDelay": 750 } }');

    await terminal.awaitOutput('watching');
    await new Promise((resolve) => setTimeout(resolve, 300));
    await terminal.sendRepeats('d', 1500);
    await new Promise((resolve) => setTimeout(resolve, 1000));
    await terminal.sendRepeats('\x1b[D', 1000);
    // A tap while LeftArrow stays down ends its repeats.
    terminal.page.terminal.terminal.sendText(' ', false);
    await terminal.awaitOutput('states [');

    const output = terminal.output.join('');

    // The tap of Space ends at its release time; LeftArrow, which repeated, with the next snapshot, which can be the same.
    assert.ok(/states \[\|d\|\|LeftArrow\|LeftArrow\+ \|(LeftArrow\|)?\]/.test(output), JSON.stringify(output));
    assert.ok((await exit) instanceof Exit.Completion, String(await exit));
  });
});
