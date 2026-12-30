import { ClientWorkerDriver } from '@typeport/duplex-client-driver-worker';
import { ChannelError } from '@typeport/duplex-transport';
import {
  formatEcho,
  Key,
  KeyMap,
  KeyPoll,
  type KeyPollResult,
  Output,
  PageGui,
  PageRouter,
  type PageChannel,
  ReadFailure,
  type OutputBatch as PageOutputBatch,
  type PollKey,
  type ReadKey,
  type ReadLine
} from 'greybel-io-web';
import { OutputBatch, ProgramChannel } from 'greybel-io-web/program';
import { openTerminal, type TerminalPage } from 'greyhack-terminal-web';
import type { TerminalArea } from 'greybel-runtime';
import terminalWasm from 'greyhack-terminal-web/greyhack-terminal-web.wasm?url';

import type { ScriptWindowFrame, ScriptWindowLayer } from '../components/script-window.js';
import type { TerminalLineLimits } from '../project/manifest.js';
import type { WasmLoader } from '../wasm.js';

interface PendingRead {
  readonly handleKey: (key: Key) => void;
  readonly cancel: () => void;
}

export class Terminal extends PageRouter {
  readonly #canvas: HTMLCanvasElement;
  readonly #windows: ScriptWindowLayer;
  readonly #screen: Promise<{ readonly page: TerminalPage; readonly channel: ProgramChannel }>;

  #pendingRead: PendingRead | undefined;
  #window: ScriptWindowFrame | undefined;
  #isPollActive = false;
  readonly #keyPoll = new KeyPoll();

  readonly #onKeyDown = (event: KeyboardEvent) => {
    if (this.#pendingRead === undefined) {
      if (!this.#isPollActive || !KeyPoll.accepts(event)) return;
      event.preventDefault();
      this.#keyPoll.recordKeyDown(event);

      return;
    }

    const key = KeyMap.findKey(event);

    if (key === undefined) return;
    event.preventDefault();
    this.#pendingRead.handleKey(key);
  };

  readonly #onKeyUp = (event: KeyboardEvent) => {
    this.#keyPoll.recordKeyUp(event);
  };

  readonly #onBlur = () => {
    this.#keyPoll.release();
  };

  constructor(canvas: HTMLCanvasElement, onText: (text: string) => void, wasm: WasmLoader, windows: ScriptWindowLayer) {
    super();

    const { port1, port2 } = new MessageChannel();

    this.#canvas = canvas;
    this.#windows = windows;
    this.#screen = wasm.load('terminal', terminalWasm).then((module) => {
      const page = openTerminal(canvas, port1, module);

      page.addTextListener(onText);

      const program = ClientWorkerDriver.adopt(port2);
      const channel = new ProgramChannel(program.transport);

      program.start();

      return { page, channel };
    });
    canvas.tabIndex = 0;
    canvas.addEventListener('keydown', this.#onKeyDown);
    canvas.addEventListener('keyup', this.#onKeyUp);
    canvas.addEventListener('blur', this.#onBlur);
  }

  get hasPendingRead(): boolean {
    return this.#pendingRead !== undefined;
  }

  /** Matches `TerminalSize::DEFAULT` in greybel-terminal-extension. */
  static readonly DEFAULT_SIZE: TerminalArea.Fields = { width: 1000, height: 600 };

  getSize(): TerminalArea.Fields | undefined {
    const { clientWidth: width, clientHeight: height } = this.#canvas;

    return width === 0 || height === 0 ? undefined : { width, height };
  }

  onResize(listener: (size: TerminalArea.Fields) => void): () => void {
    const observer = new ResizeObserver(() => {
      const size = this.getSize();

      if (size === undefined) return;
      listener(size);
    });

    observer.observe(this.#canvas);

    return () => observer.disconnect();
  }

  override handleOutputBatch(message: PageOutputBatch): void {
    this.#show(message.entries);
  }

  override handleReadLine(message: ReadLine): Promise<string> {
    let line = '';
    const showLine = (replace: boolean) =>
      this.#print(`${message.prompt}${formatEcho(line, message.echo)}`, {
        newLine: false,
        replace
      });

    showLine(false);

    return this.#readUntil((key, resolve) => {
      if (key instanceof Key.Enter) {
        this.#print('', { newLine: true, replace: false });
        resolve(line);

        return;
      }

      if (key instanceof Key.Char) line += key.value;
      else if (key instanceof Key.Backspace) line = [...line].slice(0, -1).join('');
      else return;

      showLine(true);
    });
  }

  override handleReadKey(message: ReadKey): Promise<Key> {
    this.#print(message.prompt, { newLine: false, replace: false });

    return this.#readUntil((key, resolve) => resolve(key));
  }

  override handlePollKey(_message: PollKey): KeyPollResult {
    if (!this.#isPollActive) {
      this.#isPollActive = true;
      this.#canvas.focus();
    }

    return this.#keyPoll.createResult();
  }

  createGui(page: PageChannel): PageGui {
    const gui: PageGui = new PageGui(page, (batch) => {
      this.#window ??= this.#windows.open(({ window, id, kind, values }) =>
        gui.sendEvent({ window, id, kind, values })
      );
      this.#window.apply(batch);
    });

    return gui;
  }

  closeWindow(): void {
    this.#window?.close();
    this.#window = undefined;
  }

  printLine(text: string): void {
    this.#print(text, { newLine: true, replace: false });
  }

  clear(): void {
    this.#show([new Output.Clear()]);
  }

  cancelRead(): void {
    this.#pendingRead?.cancel();
    this.#isPollActive = false;
    this.#keyPoll.clear();
  }

  /** `undefined` uses the canvas size. */
  setTerminalSize(size: TerminalArea.Fields | undefined): void {
    void this.#screen.then(({ page }) => page.setTerminalSize(size));
  }

  /** `undefined` splits long lines as the game does. */
  setLineLimits(limits: TerminalLineLimits | undefined): void {
    void this.#screen.then(({ page }) => page.setLineLimits(limits));
  }

  close(): void {
    this.cancelRead();
    this.closeWindow();
    this.#canvas.removeEventListener('keydown', this.#onKeyDown);
    this.#canvas.removeEventListener('keyup', this.#onKeyUp);
    this.#canvas.removeEventListener('blur', this.#onBlur);
    void this.#screen.then(({ page, channel }) => {
      channel.close();
      page.close();
    });
  }

  #readUntil<T>(handleKey: (key: Key, resolve: (value: T) => void) => void): Promise<T> {
    this.#canvas.focus();

    return new Promise<T>((resolve, reject) => {
      const end = () => {
        this.#pendingRead = undefined;
      };

      this.#pendingRead = {
        handleKey: (key) =>
          handleKey(key, (value) => {
            end();
            resolve(value);
          }),
        cancel: () => {
          end();
          reject(ChannelError.fail(ReadFailure.Cancellation));
        }
      };
    });
  }

  #print(text: string, options: { readonly newLine: boolean; readonly replace: boolean }): void {
    this.#show([new Output.Print({ text, ...options })]);
  }

  #show(entries: Output[]): void {
    void this.#screen.then(({ channel }) => channel.send(new OutputBatch({ entries })));
  }
}
