declare module 'page-crates/greyhack-script-window-web' {
  import type { WindowCore } from './core.js';

  export default function init(options: { module_or_path: unknown }): Promise<unknown>;

  export class ScriptWindowView implements WindowCore {
    constructor(censor: string | undefined, setup: string | undefined);
    static font_file(font: string): Uint8Array | undefined;
    apply(ops: string, time: number): void;
    apply_protocol(message: Uint8Array, time: number): void;
    apply_zip(bytes: Uint8Array, time: number): void;
    update_protocol(time: number): string;
    next_event_time(): number | undefined;
    has_window(): boolean;
    is_shown(): boolean;
    display_list(): string | undefined;
    hit_test(x: number, y: number): string | undefined;
    focus_order(): string;
    paint(pixelRatio: number): Uint8Array | undefined;
    set_native_editor(isNative: boolean): void;
    key_down(key: string, isShift: boolean): void;
    type_text(text: string): void;
    set_input_text(id: string, text: string): void;
    pointer_move(x: number, y: number): void;
    pointer_exit(): void;
    pointer_down(x: number, y: number): void;
    pointer_up(x: number, y: number): void;
    wheel(x: number, y: number, notches: number): void;
    set_focus(isFocused: boolean): void;
    perform(action: string): void;
    close(): void;
    dispose(): void;
    dump(): string;
    values(): string | undefined;
    free(): void;
  }
}
