import vscode, { Memento } from 'vscode';

export class WebAssemblyNotice {
  static readonly #KEY = 'webAssemblyNotice';

  readonly #state: Memento;

  constructor(state: Memento) {
    this.#state = state;
  }

  async show(reason: string): Promise<void> {
    if (this.#state.get<string>(WebAssemblyNotice.#KEY) === reason) return;
    await this.#state.update(WebAssemblyNotice.#KEY, reason);

    void vscode.window.showInformationMessage(
      `Greybel runs its WebAssembly programs, as the native ones can't run on this system (${reason}). ` +
        "The mock world belongs to this window and isn't saved, and importing into or running in Grey Hack isn't available."
    );
  }
}
