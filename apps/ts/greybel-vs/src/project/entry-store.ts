import type { Project } from 'greybel-project';
import vscode, { type Memento, Uri } from 'vscode';

import { EntryChoice, type EntryRecord } from './entry-choice';

export class EntryStore implements vscode.Disposable {
  static readonly #KEY = 'greybel.entries';

  readonly #state: Memento;
  readonly #changes = new vscode.EventEmitter<void>();

  readonly onDidChange = this.#changes.event;

  constructor(state: Memento) {
    this.#state = state;
  }

  readChoice(project: Project): EntryChoice {
    return new EntryChoice(
      project.getEntries().map((entry) => Uri.from(entry).toString()),
      this.#readRecords()[project.folder.toString()]
    );
  }

  async write(project: Project, changes: EntryRecord): Promise<void> {
    const records = {
      ...this.#readRecords(),
      [project.folder.toString()]: this.readChoice(project).createRecord(changes)
    };

    await this.#state.update(EntryStore.#KEY, records);
    this.#changes.fire();
  }

  dispose(): void {
    this.#changes.dispose();
  }

  #readRecords(): Readonly<Record<string, EntryRecord>> {
    return this.#state.get<Record<string, EntryRecord>>(EntryStore.#KEY, {});
  }
}
