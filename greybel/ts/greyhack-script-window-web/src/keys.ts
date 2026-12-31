import type { EditorOverlay } from './display-list.js';

const WINDOW_KEYS = new Set(['Tab', 'Enter', ' ', 'Escape', 'ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown']);

export enum KeyRoute {
  Page,
  Window
}

export interface KeyPress {
  readonly key: string;
  readonly isComposing: boolean;
  readonly ctrlKey: boolean;
  readonly metaKey: boolean;
  readonly altKey: boolean;
}

/** Grey Hack's arrow keys move focus only outside an edit. */
export function routeKey(press: KeyPress, editor: EditorOverlay | null): KeyRoute {
  if (press.isComposing || press.ctrlKey || press.metaKey || press.altKey) return KeyRoute.Page;

  if (editor === null) return WINDOW_KEYS.has(press.key) ? KeyRoute.Window : KeyRoute.Page;

  switch (press.key) {
    case 'Tab':
    case 'Escape':
      return KeyRoute.Window;
    case 'Enter':
      return editor.isMultiline ? KeyRoute.Page : KeyRoute.Window;
    default:
      return KeyRoute.Page;
  }
}

/** Wheel notches as Unity's scroll delta counts them: positive up. */
export function readWheelNotches(deltaY: number, deltaMode: number): number {
  const LINES_PER_NOTCH = 3;
  const PIXELS_PER_NOTCH = 100;

  return -deltaY / (deltaMode === 1 ? LINES_PER_NOTCH : PIXELS_PER_NOTCH);
}
