import type { NextHandler } from '@typeport/duplex-channel';

import {
  formatEcho,
  Output,
  PageRouter,
  type Key,
  type OutputBatch,
  type ReadKey,
  type ReadLine
} from '../../src/index.js';

export class RecordedPage extends PageRouter {
  readonly #lines: string[] = [''];
  readonly #render: (lines: readonly string[]) => void;

  constructor(render: (lines: readonly string[]) => void) {
    super();
    this.#render = render;
  }

  override handleOutputBatch(message: OutputBatch): void {
    for (const entry of message.entries) {
      if (entry instanceof Output.Clear) this.#lines.splice(0, this.#lines.length, '');
      else if (entry instanceof Output.Print) this.#print(entry.text, entry.newLine);
    }

    this.#render(this.#lines);
  }

  override async handleReadLine(request: ReadLine, next: NextHandler<string>): Promise<string> {
    this.#show(request.prompt, false);

    const line = await next();

    this.#show(formatEcho(line, request.echo), true);

    return line;
  }

  override handleReadKey(request: ReadKey, next: NextHandler<Key>): Promise<Key> {
    this.#show(request.prompt, false);

    return next();
  }

  #show(text: string, newLine: boolean): void {
    this.#print(text, newLine);
    this.#render(this.#lines);
  }

  #print(text: string, newLine: boolean): void {
    const [first, ...remainder] = text.split('\n');

    this.#lines[this.#lines.length - 1] += first;
    this.#lines.push(...remainder);
    if (!newLine) return;
    this.#lines.push('');
  }
}
