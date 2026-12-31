import { Output } from 'greybel-io-web';
import type { TerminalLineLimits } from 'greybel-project';
import { BinaryReader, BinaryWriter } from '@typeport/typecast-binary';

import type { JobOutput } from '../jobs/job';

export interface PreviewOutput {
  show(entries: Output[]): void;
}

export interface ScreenReader {
  /** Output that recreates the screen, not output of the program. */
  readScreen(): Promise<Output[]>;
}

/** UI pixels. */
export interface TerminalSize {
  readonly width: number;
  readonly height: number;
}

export interface SourceListObserver {
  handleEntries(source: PreviewSource, entries: Output[]): void;
  handleTerminalSize(source: PreviewSource): void;
  handleChange(): void;
}

export class PreviewSource implements PreviewOutput {
  /** `TerminalSize::DEFAULT` of greybel-terminal-extension, for a run that starts without a measured preview. */
  static readonly DEFAULT_TERMINAL_SIZE: TerminalSize = { width: 1000, height: 600 };
  /** Without a screen reader, as the game drops old lines. */
  static readonly MAX_ENTRIES = 10_000;
  /** Without a screen reader. */
  static readonly MAX_STORAGE_ENTRIES = 2_000;
  static readonly READ_UTF16_UNITS = 1 << 20;

  readonly id: number;
  readonly label: string;
  readonly lineLimits: TerminalLineLimits | undefined;
  /** Output that recreates the screen before `entries`. */
  state: Output[] = [];
  #stateUnits = 0;
  readonly entries: Output[] = [];
  isActive = true;
  /** The run's terminal size, `undefined` while it follows the preview's terminal. */
  terminalSize: TerminalSize | undefined;
  readonly #list: PreviewSourceList;
  #reader: ScreenReader | undefined;
  #read: Promise<void> | undefined;
  #units = 0;

  constructor(
    id: number,
    label: string,
    lineLimits: TerminalLineLimits | undefined,
    list: PreviewSourceList,
    entries: Output[] = [],
    isActive = true,
    state: Output[] = []
  ) {
    this.id = id;
    this.label = label;
    this.lineLimits = lineLimits;
    this.#list = list;
    this.entries.push(...entries);
    this.isActive = isActive;
    this.#setState(state);
  }

  setTerminalSize(size: TerminalSize | undefined): void {
    this.terminalSize = size;
    this.#list.observer.handleTerminalSize(this);
  }

  attachScreenReader(reader: ScreenReader): void {
    this.#reader = reader;
  }

  show(entries: Output[]): void {
    this.entries.push(...entries);

    for (const entry of entries) this.#units += PreviewSource.#count(entry);

    if (this.#reader === undefined && this.entries.length > PreviewSource.MAX_ENTRIES) {
      this.entries.splice(0, this.entries.length - PreviewSource.MAX_ENTRIES);
    }

    if (this.#units >= Math.max(PreviewSource.READ_UTF16_UNITS, this.#stateUnits)) void this.readScreen();

    this.#list.observer.handleEntries(this, entries);
  }

  readScreen(): Promise<void> {
    const reader = this.#reader;

    if (reader === undefined) return Promise.resolve();

    const count = this.entries.length;

    this.#read ??= reader
      .readScreen()
      .then(
        (state) => {
          this.#setState(state);
          this.entries.splice(0, count);
          this.#units = this.entries.reduce((units, entry) => units + PreviewSource.#count(entry), 0);
        },
        () => {
          this.#reader = undefined;
        }
      )
      .finally(() => {
        this.#read = undefined;
      });

    return this.#read;
  }

  store(): JobOutput {
    return {
      label: this.label,
      lineLimits: this.lineLimits,
      terminalSize: this.terminalSize,
      state: this.state.length === 0 ? undefined : PreviewSource.#write(this.state),
      data: PreviewSource.#write(
        this.#reader === undefined ? this.entries.slice(-PreviewSource.MAX_STORAGE_ENTRIES) : this.entries
      )
    };
  }

  static readOutput(data: readonly number[]): Output[] {
    const reader = new BinaryReader(Uint8Array.from(data));
    const count = reader.readU32();
    const entries: Output[] = [];

    for (let index = 0; index < count; index++) entries.push(Output.read(reader));
    reader.verifyEnd();

    return entries;
  }

  #setState(state: Output[]): void {
    this.state = state;
    this.#stateUnits = state.reduce((units, entry) => units + PreviewSource.#count(entry), 0);
  }

  static #write(entries: readonly Output[]): number[] {
    const writer = new BinaryWriter();

    writer.writeU32(entries.length);
    for (const entry of entries) entry.write(writer);

    return Array.from(writer.getBytes());
  }

  end(): void {
    this.isActive = false;
    this.#list.removeInactiveSources();
  }

  static #count(entry: Output): number {
    return entry instanceof Output.Print ? entry.text.length : 0;
  }
}

export class PreviewSourceList {
  static readonly MAX_SOURCES = 8;

  readonly observer: SourceListObserver;
  readonly #sources: PreviewSource[] = [];
  #currentSource: PreviewSource | null = null;
  #nextId: number;

  constructor(observer: SourceListObserver, firstId = 1) {
    this.observer = observer;
    this.#nextId = firstId;
  }

  get sources(): readonly PreviewSource[] {
    return this.#sources;
  }

  get currentSource(): PreviewSource | null {
    return this.#currentSource;
  }

  create(name: string, lineLimits: TerminalLineLimits | undefined): PreviewSource {
    const sameNameSources = this.#sources.filter(
      (source) => source.label === name || source.label.startsWith(`${name} #`)
    );
    const label = sameNameSources.some((source) => source.isActive) ? `${name} #${sameNameSources.length + 1}` : name;
    const source = new PreviewSource(this.#nextId++, label, lineLimits, this);

    this.#sources.push(source);
    this.#currentSource = source;
    this.removeInactiveSources();

    return source;
  }

  restore(id: number, output: JobOutput): PreviewSource {
    const source = new PreviewSource(
      id,
      output.label,
      output.lineLimits,
      this,
      PreviewSource.readOutput(output.data),
      false,
      output.state === undefined ? [] : PreviewSource.readOutput(output.state)
    );

    source.terminalSize = output.terminalSize;
    this.#nextId = Math.max(this.#nextId, id + 1);
    this.#sources.push(source);
    this.#currentSource = source;
    this.removeInactiveSources();

    return source;
  }

  select(id: number): boolean {
    const source = this.#sources.find((candidate) => candidate.id === id);

    if (source === undefined || source === this.#currentSource) return false;
    this.#currentSource = source;
    this.observer.handleChange();

    return true;
  }

  removeInactiveSources(): void {
    for (let index = 0; this.#sources.length > PreviewSourceList.MAX_SOURCES && index < this.#sources.length;) {
      const source = this.#sources[index]!;

      if (source.isActive || source === this.#currentSource) index++;
      else this.#sources.splice(index, 1);
    }

    this.observer.handleChange();
  }
}
