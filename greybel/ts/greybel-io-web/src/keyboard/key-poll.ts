import { Key, KeyPollResult } from '../io.generated.js';
import { KeyMap } from './key-map.js';

/** Grey Hack polls return the latest press, otherwise the current key; presses between polls are not queued. */
export class KeyPoll {
  #downKey: { readonly code: string; readonly key: Key } | undefined;
  #latestPress: Key | undefined;
  #presses: Key[] = [];
  #activeKeys: { readonly code: string; readonly key: Key }[] = [];

  static accepts(event: KeyboardEvent): boolean {
    const key = KeyMap.findKey(event);

    if (key === undefined || event.ctrlKey || event.altKey || event.metaKey) return false;

    return !(key instanceof Key.Shift || key instanceof Key.Control || key instanceof Key.Alt);
  }

  recordKeyDown(event: KeyboardEvent): void {
    const key = KeyMap.findKey(event);

    if (key === undefined || event.repeat) return;
    this.#downKey = { code: event.code, key };
    this.#latestPress = key;
    this.#presses.push(key);
    if (this.#activeKeys.some((active) => active.code === event.code)) return;
    this.#activeKeys.push({ code: event.code, key });
  }

  recordKeyUp(event: KeyboardEvent): void {
    this.#activeKeys = this.#activeKeys.filter((active) => active.code !== event.code);
    if (this.#downKey?.code !== event.code) return;
    this.#downKey = undefined;
  }

  /** For terminals without key-up events. */
  press(key: Key): void {
    this.#latestPress = key;
    this.#presses.push(key);
  }

  /** As the game does when the terminal loses focus. */
  release(): void {
    this.#downKey = undefined;
    this.#activeKeys = [];
  }

  clear(): void {
    this.#downKey = undefined;
    this.#latestPress = undefined;
    this.#presses = [];
    this.#activeKeys = [];
  }

  poll(): Key | undefined {
    const key = this.#latestPress ?? this.#downKey?.key;

    this.#latestPress = undefined;

    return key;
  }

  createResult(): KeyPollResult {
    const presses = this.#presses;

    this.#presses = [];

    return new KeyPollResult({
      key: this.poll(),
      presses,
      activeKeys: this.#activeKeys.map((active) => active.key)
    });
  }

  /** For terminals without key-up events; the runtime derives active keys from keyboard repeats. */
  createPressResult(): KeyPollResult {
    const presses = this.#presses;

    this.#presses = [];

    return new KeyPollResult({ key: this.poll(), presses });
  }
}
