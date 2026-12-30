import { ChannelError } from '@typeport/duplex-transport';
import {
  Key,
  KeyPoll,
  type KeyPollResult,
  Output,
  type PageChannel,
  PageGui,
  PageRouter,
  ReadFailure,
  type OutputBatch,
  type ReadKey,
  type ReadLine
} from 'greybel-io-web';
import type { TerminalLineLimits } from 'greybel-project';
import {
  LineLimits,
  ReadScreen,
  Render,
  RichText,
  ScreenOutput,
  ScreenUpdate,
  ShowOutput,
  type TerminalChannel
} from 'greyhack-terminal-text';
import { type Disposable, EventEmitter } from 'vscode';

import PseudoTerminal from '../debug/pseudo-terminal';
import type { PreviewOutput, ScreenReader } from '../preview/source-list';
import type { RunWindowFactory, RunWindowManager } from '../script-window/run-window-manager';
import { KeyDecoder } from './terminal-keys';

export class TerminalPage extends PageRouter implements ScreenReader {
  readonly terminal: PseudoTerminal;
  readonly #channel: TerminalChannel;
  readonly #preview: PreviewOutput;
  readonly #keyDecoder = new KeyDecoder();
  readonly #endEvent = new EventEmitter<void>();
  readonly #windows: RunWindowManager;

  #printQueue: Promise<void> = Promise.resolve();
  #isOver = false;
  #lineLimits: LineLimits | undefined;
  #hasPendingRead = false;
  #updateCount = 0;
  /**
   * VS Code terminals report no key-ups: every character, auto-repeats included, is a press, and the runtime derives
   * the keys down from the repeats.
   */
  #keyPoll: KeyPoll | undefined;
  #keyListener: Disposable | undefined;

  constructor(channel: TerminalChannel, page: PageChannel, preview: PreviewOutput, windows: RunWindowFactory) {
    super();
    PseudoTerminal.activeTerminal?.dispose();
    this.terminal = new PseudoTerminal('greybel');
    this.#channel = channel;
    this.#preview = preview;

    const gui = new PageGui(page, (batch) => this.#windows.apply(batch));

    this.#windows = windows.createRun((event) => gui.sendEvent(event));
    page.use(gui, this);
    this.terminal.focus();
  }

  get updateCount(): number {
    return this.#updateCount;
  }

  override handleOutputBatch(message: OutputBatch): void {
    if (message.update !== undefined) this.#updateCount++;
    void this.#show(message.entries);
    this.#preview.show(message.entries);
  }

  async readScreen(): Promise<Output[]> {
    const { entries } = await this.#channel.send(new ReadScreen());

    return entries.map((entry) =>
      entry instanceof ScreenOutput.Print
        ? new Output.Print({ text: entry.text, newLine: entry.newLine, replace: entry.replace })
        : new Output.Clear()
    );
  }

  override async handleReadLine(message: ReadLine): Promise<string> {
    await this.#showPrompt(message.prompt);

    this.#hasPendingRead = true;

    const line = await this.terminal.waitForInput(this.#endEvent.event, message.prompt, message.echo);

    this.#hasPendingRead = false;

    if (this.#isOver) throw ChannelError.fail(ReadFailure.Cancellation);

    return line;
  }

  override async handleReadKey(message: ReadKey): Promise<Key> {
    await this.#showPrompt(message.prompt);

    this.#hasPendingRead = true;

    const input = await this.terminal.waitForKeyPress(this.#endEvent.event);

    this.#hasPendingRead = false;

    if (this.#isOver || input === '') throw ChannelError.fail(ReadFailure.Cancellation);

    return this.#keyDecoder.decodeKey(input);
  }

  override handlePollKey(): KeyPollResult {
    if (this.#keyPoll === undefined) {
      const keyPoll = new KeyPoll();

      this.#keyPoll = keyPoll;
      this.#keyListener = this.terminal.onInput((input) => {
        if (this.#hasPendingRead) return;
        for (const key of this.#keyDecoder.decodeKeys(input)) keyPoll.press(key);
      });
      this.terminal.focus();
    }

    return this.#keyPoll.createPressResult();
  }

  /** `undefined` splits long lines as the game does. */
  setLineLimits(limits: TerminalLineLimits | undefined): void {
    this.#lineLimits = limits === undefined ? undefined : new LineLimits(limits);
  }

  printError(text: string): void {
    this.#printQueue = this.#printQueue.then(() => {
      if (this.terminal.isDisposed) return;
      this.terminal.print(`\x1b[31m${text}\x1b[0m`);
    });
  }

  end(): void {
    this.#windows.end();
    this.#keyListener?.dispose();
    this.#isOver = true;
    this.#endEvent.fire();
  }

  #showPrompt(prompt: string): Promise<void> {
    const entry = new Output.Print({ text: prompt, newLine: false, replace: false });
    const display = this.#show([entry]);

    this.#preview.show([entry]);

    return display;
  }

  /**
   * The runtime's screen executes terminal extension commands; the terminal shows what it returns. The entries reach
   * the runtime before this returns, so a later `readScreen` includes them.
   */
  #show(entries: Output[]): Promise<void> {
    const columns = this.terminal.dimensions?.columns ?? 0;
    const display = this.#showOutput(entries).then(async (update) => {
      if (update instanceof ScreenUpdate.Redraw) {
        return {
          update,
          texts: await this.#render([new RichText({ text: update.text, columns, lineLimits: this.#lineLimits })])
        };
      }

      const changes = update instanceof ScreenUpdate.Append ? update.changes : [];
      const prints = changes.filter((change) => change instanceof ScreenOutput.Print);
      const texts = await this.#render(
        prints.map(
          (print) =>
            new RichText({ text: print.text, columns: print.newLine ? columns : 0, lineLimits: this.#lineLimits })
        )
      );

      return { update, texts };
    });

    this.#printQueue = this.#printQueue.then(async () => {
      const { update, texts } = await display;

      // A new session's page disposed this terminal.
      if (this.terminal.isDisposed) return;
      if (update instanceof ScreenUpdate.Redraw) {
        this.terminal.replacePrintedText(texts[0] ?? '');

        return;
      }

      let index = 0;

      for (const change of update instanceof ScreenUpdate.Append ? update.changes : []) {
        if (change instanceof ScreenOutput.Clear) {
          this.terminal.clear();
        } else if (change instanceof ScreenOutput.Print) {
          const text = texts[index++]!;

          if (change.replace) this.terminal.replaceLastLine(text);
          else this.terminal.print(text, change.newLine);
        }
      }
    });

    return this.#printQueue;
  }

  async #showOutput(entries: Output[]): Promise<ScreenUpdate> {
    const changes = entries.map((entry) =>
      entry instanceof Output.Print
        ? new ScreenOutput.Print({ text: entry.text, newLine: entry.newLine, replace: entry.replace })
        : new ScreenOutput.Clear()
    );

    try {
      return await this.#channel.send(new ShowOutput({ entries: changes }));
    } catch {
      return new ScreenUpdate.Append({ changes });
    }
  }

  async #render(texts: RichText[]): Promise<string[]> {
    if (texts.length === 0) return [];
    try {
      return (await this.#channel.send(new Render({ texts }))).texts;
    } catch {
      return texts.map(({ text }) => text);
    }
  }
}
