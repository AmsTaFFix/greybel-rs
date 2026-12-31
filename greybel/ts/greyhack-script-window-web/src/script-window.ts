import { ApplyGuiOps, GuiEvent, type GuiEventKind, type GuiOp } from 'greybel-io-web';
import { BinaryWriter } from '@typeport/typecast-binary';

import type { FontFileReader, WindowCore } from './core.js';
import type { DisplayList, HitPart, WindowAction } from './display-list.js';
import { KeyRoute, readWheelNotches, routeKey } from './keys.js';
import { NativeEditor } from './native-editor.js';

export interface ScriptWindowOptions {
  /** Events are emitted in order after the game's 200 ms spacing and de-duplication. */
  readonly onEvent: (event: GuiEvent) => void;
  /** CSS pixels per window unit; 1 by default. */
  readonly scale?: number;
  /** The page's clock in milliseconds; `performance.now` by default. */
  readonly now?: () => number;
  /** Runs `frame` before the next repaint; `requestAnimationFrame` by default. */
  readonly requestFrame?: (frame: () => void) => () => void;
}

interface EventBody {
  readonly window: number;
  readonly id: string | null;
  readonly kind: GuiEventKind;
  readonly values: Record<string, string>;
}

export class ScriptWindowController {
  readonly #root: HTMLDivElement;
  readonly #canvas: HTMLCanvasElement;
  readonly #core: WindowCore;
  readonly #editor: NativeEditor;
  readonly #options: ScriptWindowOptions;
  readonly #scale: number;
  readonly #now: () => number;
  readonly #requestFrame: (frame: () => void) => () => void;
  #list: DisplayList | undefined;
  #isDirty = true;
  #isShown = false;
  #cancelFrame: (() => void) | undefined;

  constructor(element: HTMLElement, core: WindowCore, readFontFile: FontFileReader, options: ScriptWindowOptions) {
    const document = element.ownerDocument;

    this.#core = core;
    this.#options = options;
    this.#scale = options.scale ?? 1;
    this.#now = options.now ?? (() => performance.now());
    this.#requestFrame = options.requestFrame ?? ScriptWindowController.#requestAnimationFrame;
    this.#root = document.createElement('div');
    this.#root.className = 'greyhack-script-window';
    this.#root.tabIndex = 0;
    this.#root.style.cssText = 'position:relative;display:none;outline:none;width:max-content';
    this.#canvas = document.createElement('canvas');
    this.#canvas.style.display = 'block';
    this.#root.append(this.#canvas);
    element.append(this.#root);
    this.#editor = new NativeEditor(this.#root, readFontFile, {
      onInput: (id, text) => this.#setInputText(id, text)
    });
    core.set_native_editor(true);
    this.#listen();
    this.#scheduleFrame();
  }

  get element(): HTMLElement {
    return this.#root;
  }

  apply(ops: ApplyGuiOps | readonly GuiOp[]): void {
    const message = ops instanceof ApplyGuiOps ? ops : new ApplyGuiOps({ ops: [...ops] });
    const writer = new BinaryWriter();

    message.write(writer);
    this.#core.apply_protocol(writer.getBytes(), this.#now());
    this.#refresh();
  }

  /** The game's ops: the JSON of `List<GuiOp>`, or `GuiOpsClientRpc`'s zipped bytes. */
  applyGame(ops: string | Uint8Array): void {
    if (typeof ops === 'string') {
      this.#core.apply(ops, this.#now());
    } else {
      this.#core.apply_zip(ops, this.#now());
    }

    this.#refresh();
  }

  update(time = this.#now()): void {
    const events = JSON.parse(this.#core.update_protocol(time)) as EventBody[];

    for (const { window, id, kind, values } of events) {
      this.#options.onEvent(new GuiEvent({ window, id: id ?? undefined, kind, values }));
    }

    if (events.length === 0) return;

    this.#refresh();
  }

  getDisplayList(): DisplayList | undefined {
    return this.#list;
  }

  /** Coordinates are in window units. */
  hitTest(x: number, y: number): HitPart | undefined {
    const part = this.#core.hit_test(x, y);

    return part === undefined ? undefined : (JSON.parse(part) as HitPart);
  }

  perform(action: WindowAction): void {
    this.#core.perform(JSON.stringify(action));
    this.#refresh();
  }

  /** `close` is emitted in the next frame. */
  close(): void {
    this.#core.close();
    this.#refresh();
  }

  getDump(): string {
    return this.#core.dump();
  }

  /** The open window's `values` as its next event sends them; for a page that sends `close` itself. */
  getValues(): Record<string, string> | undefined {
    const json = this.#core.values();

    return json === undefined ? undefined : (JSON.parse(json) as Record<string, string>);
  }

  render(): void {
    if (!this.#isDirty) return;

    this.#isDirty = false;

    const list = this.#list;

    if (list === undefined || !this.#core.is_shown()) {
      this.#root.style.display = 'none';

      return;
    }

    this.#root.style.display = 'block';
    this.#paint(list);
  }

  dispose(): void {
    this.#cancelFrame?.();
    this.#cancelFrame = undefined;
    this.#core.dispose();
    this.#core.free();
    this.#root.remove();
  }

  #listen(): void {
    const root = this.#root;
    const canvas = this.#canvas;

    root.addEventListener('keydown', (event) => this.#onKeyDown(event));
    root.addEventListener('focusin', () => this.#setFocus(true));
    root.addEventListener('focusout', (event) => {
      if (event.relatedTarget instanceof Node && root.contains(event.relatedTarget)) return;

      this.#setFocus(false);
    });
    canvas.addEventListener('pointerdown', (event) => {
      if (event.button !== 0) return;

      event.preventDefault();
      canvas.setPointerCapture?.(event.pointerId);
      root.focus({ preventScroll: true });
      this.#core.pointer_down(...this.#toWindow(event));
      this.#refresh();
    });
    canvas.addEventListener('pointerup', (event) => {
      if (event.button !== 0) return;

      this.#core.pointer_up(...this.#toWindow(event));
      this.#refresh();
    });
    canvas.addEventListener('pointermove', (event) => {
      this.#core.pointer_move(...this.#toWindow(event));
      this.#isDirty = true;
    });
    canvas.addEventListener('pointerleave', () => {
      this.#core.pointer_exit();
      this.#isDirty = true;
    });
    canvas.addEventListener(
      'wheel',
      (event) => {
        event.preventDefault();
        this.#core.wheel(...this.#toWindow(event), readWheelNotches(event.deltaY, event.deltaMode));
        this.#refresh();
      },
      { passive: false }
    );
  }

  #onKeyDown(event: KeyboardEvent): void {
    if (routeKey(event, this.#editor.editor ?? null) === KeyRoute.Page) return;

    event.preventDefault();
    this.#core.key_down(event.key, event.shiftKey);
    this.#refresh();

    if (this.#editor.field !== undefined || this.#root.ownerDocument.activeElement === this.#root) return;

    this.#root.focus({ preventScroll: true });
  }

  #setInputText(id: string, text: string): void {
    try {
      this.#core.set_input_text(id, text);
    } finally {
      this.#refresh();
    }
  }

  #setFocus(isFocused: boolean): void {
    this.#core.set_focus(isFocused);
    this.#refresh();
  }

  /** Sizes the canvas and the native field at once, before the next paint, so the next clicks and keys reach them. */
  #refresh(): void {
    const json = this.#core.display_list();
    const list = json === undefined ? undefined : (JSON.parse(json) as DisplayList);
    const isShown = list !== undefined && this.#core.is_shown();

    this.#list = list;
    this.#isDirty = true;

    if (list === undefined || !isShown) {
      this.#editor.remove();
    } else {
      this.#canvas.style.width = `${list.bounds.width * this.#scale}px`;
      this.#canvas.style.height = `${list.bounds.height * this.#scale}px`;
      this.#editor.update(list.editor, list.bounds, this.#scale);
    }

    if (isShown && !this.#isShown && this.#editor.field === undefined) {
      this.#root.style.display = 'block';
      this.#root.focus({ preventScroll: true });
    }

    this.#isShown = isShown;
  }

  #paint(list: DisplayList): void {
    const ratio = this.#scale * (this.#root.ownerDocument.defaultView?.devicePixelRatio ?? 1);
    const rgba = this.#core.paint(ratio);
    // The core sizes the image in single precision: ceil(width × ratio).
    const width = Math.max(1, Math.ceil(Math.fround(Math.fround(list.bounds.width) * Math.fround(ratio))));
    const canvas = this.#canvas;

    if (rgba === undefined || rgba.length === 0) return;

    const height = rgba.length / 4 / width;

    canvas.width = width;
    canvas.height = height;
    canvas.getContext('2d')?.putImageData(new ImageData(new Uint8ClampedArray(rgba), width, height), 0, 0);
  }

  #toWindow(event: MouseEvent): [number, number] {
    const area = this.#canvas.getBoundingClientRect();
    const bounds = this.#list?.bounds ?? { x: 0, y: 0 };

    return [(event.clientX - area.left) / this.#scale + bounds.x, (event.clientY - area.top) / this.#scale + bounds.y];
  }

  #scheduleFrame(): void {
    this.#cancelFrame = this.#requestFrame(() => {
      this.update();
      this.render();
      this.#scheduleFrame();
    });
  }

  static #requestAnimationFrame(frame: () => void): () => void {
    const handle = requestAnimationFrame(frame);

    return () => cancelAnimationFrame(handle);
  }
}
