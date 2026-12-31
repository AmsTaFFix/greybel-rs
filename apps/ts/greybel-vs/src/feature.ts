import type { Disposable } from 'vscode';

export abstract class Feature implements Disposable {
  readonly #disposables: Disposable[] = [];

  dispose(): void {
    while (this.#disposables.length > 0) this.#disposables.pop()?.dispose();
  }

  protected register(...disposables: Disposable[]): void {
    this.#disposables.push(...disposables);
  }
}
