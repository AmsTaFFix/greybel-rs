import { ApplyGuiOps, type GuiEvent } from 'greybel-io-web';
import { mount, type DisplayList, type ScriptWindowMount } from 'greyhack-script-window-web';
import { BinaryReader } from '@typeport/typecast-binary';

export class WindowPage {
  readonly #status: HTMLElement;
  readonly #window: ScriptWindowMount;
  readonly #source: EventSource;

  constructor(status: HTMLElement, host: HTMLElement) {
    this.#status = status;
    this.#window = mount(host, {
      wasm: new URL('window.wasm', location.href),
      onEvent: (event) => void this.#post(event)
    });
    this.#source = new EventSource('ops');
    this.#source.addEventListener('open', () => this.#show('Connected to greybel.'));
    this.#source.addEventListener('ops', (message) => this.#apply(message.data as string));
    this.#source.addEventListener('end', () => this.#end());
    this.#source.addEventListener('error', () => this.#show('The connection to greybel ended.'));
    void this.#window.ready.catch((error: unknown) => this.#show(`The window failed to load: ${String(error)}`));
  }

  getDisplayList(): DisplayList | undefined {
    return this.#window.getDisplayList();
  }

  /** One `ApplyGuiOps` in its binary codec, base64-encoded. */
  #apply(data: string): void {
    const bytes = Uint8Array.from(atob(data), (character) => character.charCodeAt(0));
    const reader = new BinaryReader(bytes);
    const message = ApplyGuiOps.read(reader);

    reader.verifyEnd();
    this.#window.apply(message);
  }

  async #post(event: GuiEvent): Promise<void> {
    const body = JSON.stringify({ window: event.window, id: event.id, kind: event.kind, values: event.values });
    const response = await fetch('event', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body });

    if (response.ok) return;

    this.#show(`greybel refused the event: ${response.status}`);
  }

  #end(): void {
    this.#source.close();
    this.#show('The program ended; the window no longer updates.');
  }

  #show(text: string): void {
    this.#status.textContent = text;
  }
}

declare global {
  interface Window {
    windowPage: WindowPage;
  }
}

window.windowPage = new WindowPage(document.getElementById('status')!, document.getElementById('window')!);
