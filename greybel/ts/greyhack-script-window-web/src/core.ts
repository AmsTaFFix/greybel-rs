/// <reference path="./crates.d.ts" />
import initCrate, { ScriptWindowView } from 'page-crates/greyhack-script-window-web';
import type { WasmSource } from 'wasm-host/worker';

/** Times are page milliseconds. Errors are thrown as strings. */
export interface WindowCore {
  /** One flush of game JSON. */
  apply(ops: string, time: number): void;
  /** The IO protocol's `ApplyGuiOps` in its binary codec. */
  apply_protocol(message: Uint8Array, time: number): void;
  /** `GuiOpsClientRpc`'s zipped JSON. */
  apply_zip(bytes: Uint8Array, time: number): void;
  /** The IO protocol's `GuiEvent` fields as JSON. */
  update_protocol(time: number): string;
  next_event_time(): number | undefined;
  has_window(): boolean;
  is_shown(): boolean;
  display_list(): string | undefined;
  hit_test(x: number, y: number): string | undefined;
  focus_order(): string;
  /** RGBA rows of the display list's bounds at the pixel ratio. */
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
  /** The open window's `values` as its next event sends them, as a JSON object. */
  values(): string | undefined;
  free(): void;
}

/** TextMesh Pro font bytes for the native field's `FontFace`. */
export type FontFileReader = (font: string) => Uint8Array | undefined;

export interface CoreBundle {
  readonly core: WindowCore;
  readonly readFontFile: FontFileReader;
}

export async function loadCore(wasm: WasmSource | PromiseLike<WasmSource>): Promise<CoreBundle> {
  const source = await wasm;

  await initCrate({ module_or_path: source instanceof URL ? source.href : source });

  return {
    core: new ScriptWindowView(undefined, undefined),
    readFontFile: (font) => ScriptWindowView.font_file(font)
  };
}
