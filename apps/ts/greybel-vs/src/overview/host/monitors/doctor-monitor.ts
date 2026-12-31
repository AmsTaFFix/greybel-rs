import vscode from 'vscode';

import type { DoctorReport } from '../../../doctor/doctor.generated';
import { DoctorCheckTable } from '../../../doctor/check-table';
import type { DoctorTool } from '../../../doctor/tool';
import type { DoctorState } from '../../messages';

export class DoctorMonitor implements vscode.Disposable {
  readonly #tool: DoctorTool;
  readonly #changes = new vscode.EventEmitter<void>();
  #state: DoctorState = {
    checks: null,
    failure: null,
    activeFix: null,
    progress: null,
    isCheckActive: false
  };

  #report: DoctorReport | null = null;
  #check: Promise<void> | undefined;

  readonly onDidChange = this.#changes.event;

  constructor(tool: DoctorTool) {
    this.#tool = tool;
  }

  get state(): DoctorState {
    return this.#state;
  }

  refresh(): Promise<void> {
    if (this.#state.activeFix !== null) return Promise.resolve();

    this.#update({ failure: null });
    this.#check ??= this.#read().finally(() => {
      this.#check = undefined;
    });

    return this.#check;
  }

  async applyFix(id: string): Promise<boolean> {
    if (this.#state.activeFix !== null) return false;

    const fix = this.#report?.checks.find(
      (check) => check.fix !== null && DoctorCheckTable.getFixId(check.fix) === id
    )?.fix;

    if (fix === undefined || fix === null) {
      this.#update({ failure: `No check has the fix ${id}.` });

      return false;
    }

    this.#update({ activeFix: id, progress: null, failure: null });

    try {
      this.#show(await this.#tool.applyFix(fix, (progress) => this.#update({ progress })));
      this.#update({ activeFix: null, progress: null });

      return true;
    } catch (error) {
      this.#update({ failure: DoctorMonitor.#describeError(error), activeFix: null, progress: null });
      void this.#read();

      return false;
    }
  }

  dispose(): void {
    this.#changes.dispose();
  }

  async #read(): Promise<void> {
    this.#update({ isCheckActive: true });

    try {
      this.#show(await this.#tool.readReport());
      this.#update({ isCheckActive: false });
    } catch (error) {
      this.#update({ failure: DoctorMonitor.#describeError(error), isCheckActive: false });
    }
  }

  #show(report: DoctorReport): void {
    this.#report = report;
    this.#update({ checks: DoctorCheckTable.create(report) });
  }

  #update(changes: Partial<DoctorState>): void {
    this.#state = { ...this.#state, ...changes };
    this.#changes.fire();
  }

  static #describeError(error: unknown): string {
    return error instanceof Error ? error.message : String(error);
  }
}
