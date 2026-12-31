import type { GuiEvent } from 'greybel-io-web';

import { ScriptWindowController } from '../../src/index.js';
import { FakeCore } from './fake-core.js';

export interface WindowTestContext {
  readonly core: FakeCore;
  readonly window: ScriptWindowController;
  readonly events: GuiEvent[];
  readonly runFrame: () => void;
}

export function openWindow(core = new FakeCore(), scale = 1): WindowTestContext {
  const events: GuiEvent[] = [];
  let frame: (() => void) | undefined;
  const window = new ScriptWindowController(document.body, core, () => undefined, {
    onEvent: (event) => events.push(event),
    scale,
    now: () => 1000,
    requestFrame: (next) => {
      frame = next;

      return () => (frame = undefined);
    }
  });

  window.applyGame('[]');

  return { core, window, events, runFrame: () => frame?.() };
}

export function pressKey(target: Element, key: string, init: KeyboardEventInit = {}): KeyboardEvent {
  const event = new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true, ...init });

  target.dispatchEvent(event);

  return event;
}
