import vscode from 'vscode';
import { DaemonFailure } from 'greybel-daemon-client/web';
import type { WorldDescription } from 'greybel-runtime-client';

import type { WorldStorage } from '../../../daemon/world';

export class WorldMonitor implements vscode.Disposable {
  readonly #storage: WorldStorage;
  readonly #changes = new vscode.EventEmitter<void>();
  #worlds: readonly WorldDescription[] | null = null;
  #worldServerSubscription: vscode.Disposable | undefined;

  readonly onDidChange = this.#changes.event;

  constructor(storage: WorldStorage) {
    this.#storage = storage;
  }

  /** Absent until the daemon lists them. */
  get worlds(): readonly WorldDescription[] | null {
    return this.#worlds;
  }

  async refresh(): Promise<void> {
    try {
      this.#updateWorlds(await this.#storage.list());
    } catch (error) {
      this.#report(error);
    }
  }

  async delete(seed: string, stop: boolean): Promise<void> {
    await this.#storage.delete(seed, stop);
    await this.refresh();
  }

  setWatched(isWatched: boolean): void {
    if (!isWatched) {
      this.#stopWatch();

      return;
    }

    this.#worldServerSubscription ??= this.#storage.subscribeWorldServerChange(() => void this.#refreshRunning());
  }

  dispose(): void {
    this.#stopWatch();
    this.#changes.dispose();
  }

  #stopWatch(): void {
    this.#worldServerSubscription?.dispose();
    this.#worldServerSubscription = undefined;
  }

  async #refreshRunning(): Promise<void> {
    if (this.#worlds === null) return;

    try {
      this.#updateWorlds(await this.#storage.describeWorlds(this.#worlds.map(({ entry }) => entry)));
    } catch (error) {
      this.#report(error);
    }
  }

  #updateWorlds(worlds: readonly WorldDescription[] | null): void {
    this.#worlds = worlds;
    this.#changes.fire();
  }

  #report(error: unknown): void {
    if (error instanceof DaemonFailure && error.isAbsent) {
      this.#updateWorlds(null);

      return;
    }

    void vscode.window.showErrorMessage(
      `Saved worlds couldn't be listed: ${error instanceof Error ? error.message : String(error)}`
    );
  }
}
