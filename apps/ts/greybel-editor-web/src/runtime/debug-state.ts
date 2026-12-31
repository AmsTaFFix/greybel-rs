import { StopReason, type Evaluation, type SourceLocation } from 'greybel-runtime';

export interface ConsoleEntry {
  readonly kind: 'input' | 'output' | 'error' | 'log';
  readonly text: string;
  readonly evaluation?: Evaluation;
  readonly stopNumber: number;
}

const STOP_REASONS: Readonly<Record<StopReason, string>> = {
  [StopReason.Entry]: 'Paused on entry',
  [StopReason.Breakpoint]: 'Paused on breakpoint',
  [StopReason.Debugger]: 'Paused on debugger statement',
  [StopReason.Step]: 'Paused after step',
  [StopReason.Pause]: 'Paused'
};

export class DebugState {
  isActive = false;
  stopReason: StopReason | undefined;
  stopLocation: SourceLocation | undefined;
  /** Incremented on each stop; variable and evaluation references are valid only until the next one. */
  stopNumber = 0;
  readonly openPaths = new Set<string>();
  /** Inputs, oldest first. */
  readonly history: string[] = [];
  entries: readonly ConsoleEntry[] = [];

  start(): void {
    this.isActive = true;
    this.clearStop();
    this.entries = [];
  }

  finish(): void {
    this.isActive = false;
    this.clearStop();
  }

  clearStop(): void {
    this.stopReason = undefined;
    this.stopLocation = undefined;
  }

  recordStop(reason: StopReason, location: SourceLocation | undefined): void {
    this.stopReason = reason;
    this.stopLocation = location;
    this.stopNumber += 1;
  }

  addEntry(kind: ConsoleEntry['kind'], text: string, evaluation?: Evaluation): void {
    this.entries = [...this.entries, { kind, text, evaluation, stopNumber: this.stopNumber }];
  }

  addInput(code: string): void {
    if (this.history[this.history.length - 1] !== code) this.history.push(code);
    this.addEntry('input', code);
  }

  describeStop(describeLocation: (location: SourceLocation) => string): string | undefined {
    if (this.stopReason === undefined) return undefined;

    const locationSuffix = this.stopLocation === undefined ? '' : ` at ${describeLocation(this.stopLocation)}`;

    return `${STOP_REASONS[this.stopReason]}${locationSuffix}`;
  }
}
