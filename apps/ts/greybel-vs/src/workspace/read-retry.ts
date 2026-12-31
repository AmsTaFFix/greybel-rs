/**
 * Git and editors can truncate a file before writing it, so a read during the write sees it empty or cut off. A warning
 * shown for that content cannot be withdrawn.
 */
export class ReadRetry {
  static readonly DELAY_MS = 300;

  readonly #delayMs: number;

  constructor(delayMs: number = ReadRetry.DELAY_MS) {
    this.#delayMs = delayMs;
  }

  /** Reads once more after the delay if the read fails, and throws only if that read fails too. */
  async run<T>(read: () => Promise<T>): Promise<T> {
    try {
      return await read();
    } catch {
      await new Promise((resolve) => setTimeout(resolve, this.#delayMs));

      return read();
    }
  }
}
