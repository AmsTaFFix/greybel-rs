import type { DisplayList, EditorOverlay, WindowCore } from '../../src/index.js';

export type CoreCall = readonly [string, ...unknown[]];

const STYLE = {
  font: 'Rubik-Regular SDF',
  size: 16,
  color: '#323232FF',
  isBold: false,
  isItalic: false,
  alignment: 'left',
  verticalAlignment: 'middle',
  isWrapping: false,
  isRichText: false,
  margin: { left: 10, right: 10, top: 5, bottom: 5 }
} as const;

export function createEditor(fields: Partial<EditorOverlay> = {}): EditorOverlay {
  return {
    id: 'name',
    rect: { x: 26, y: 94, width: 248, height: 20 },
    clip: { x: 24, y: 92, width: 252, height: 24 },
    text: 'bob',
    caret: 3,
    anchor: 0,
    isPassword: false,
    isMultiline: false,
    characterLimit: 256,
    style: STYLE,
    caretColor: '#323232FF',
    caretWidth: 1,
    selectionColor: '#A8CEFFC0',
    ...fields
  };
}

export function createDisplayList(editor: EditorOverlay | null = null): DisplayList {
  return {
    width: 300,
    height: 200,
    bounds: { x: -8, y: -8, width: 316, height: 216 },
    items: [],
    regions: [],
    focus: ['name', 'ok'],
    selection: editor === null ? null : { kind: 'widget', id: editor.id },
    editor
  };
}

export class FakeCore implements WindowCore {
  readonly calls: CoreCall[] = [];
  list: DisplayList | undefined = createDisplayList();
  isShown = true;
  events: unknown[] = [];

  apply(ops: string, time: number): void {
    this.calls.push(['apply', ops, time]);
  }

  apply_protocol(message: Uint8Array, time: number): void {
    this.calls.push(['apply_protocol', message, time]);
  }

  apply_zip(bytes: Uint8Array, time: number): void {
    this.calls.push(['apply_zip', bytes, time]);
  }

  update_protocol(): string {
    return JSON.stringify(this.events.splice(0));
  }

  next_event_time(): number | undefined {
    return undefined;
  }

  has_window(): boolean {
    return this.list !== undefined;
  }

  is_shown(): boolean {
    return this.isShown;
  }

  display_list(): string | undefined {
    return this.list === undefined ? undefined : JSON.stringify(this.list);
  }

  hit_test(): string | undefined {
    return JSON.stringify({ kind: 'body' });
  }

  focus_order(): string {
    return JSON.stringify(this.list?.focus ?? []);
  }

  paint(): Uint8Array | undefined {
    return new Uint8Array(316 * 216 * 4);
  }

  set_native_editor(isNative: boolean): void {
    this.calls.push(['set_native_editor', isNative]);
  }

  key_down(key: string, isShift: boolean): void {
    this.calls.push(['key_down', key, isShift]);
  }

  type_text(text: string): void {
    this.calls.push(['type_text', text]);
  }

  set_input_text(id: string, text: string): void {
    this.calls.push(['set_input_text', id, text]);
  }

  pointer_move(x: number, y: number): void {
    this.calls.push(['pointer_move', x, y]);
  }

  pointer_exit(): void {
    this.calls.push(['pointer_exit']);
  }

  pointer_down(x: number, y: number): void {
    this.calls.push(['pointer_down', x, y]);
  }

  pointer_up(x: number, y: number): void {
    this.calls.push(['pointer_up', x, y]);
  }

  wheel(x: number, y: number, notches: number): void {
    this.calls.push(['wheel', x, y, notches]);
  }

  set_focus(isFocused: boolean): void {
    this.calls.push(['set_focus', isFocused]);
  }

  perform(action: string): void {
    this.calls.push(['perform', action]);
  }

  close(): void {
    this.calls.push(['close']);
  }

  dispose(): void {
    this.calls.push(['dispose']);
  }

  dump(): string {
    return '';
  }

  values(): string | undefined {
    return undefined;
  }

  free(): void {
    this.calls.push(['free']);
  }

  find(name: string): unknown[][] {
    return this.calls.filter(([call]) => call === name).map(([, ...values]) => values);
  }
}
