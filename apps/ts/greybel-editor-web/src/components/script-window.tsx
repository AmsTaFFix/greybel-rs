import { ApplyGuiOps, GuiOp, type GuiBatch, type GuiEvent } from 'greybel-io-web';
import { mount, type HitPart, type ScriptWindowMount } from 'greyhack-script-window-web';
import scriptWindowWasm from 'greyhack-script-window-web/greyhack-script-window-web.wasm?url';
import { useEffect, useRef } from 'preact/hooks';

import type { WasmLoader } from '../wasm.js';

interface Point {
  readonly x: number;
  readonly y: number;
}

interface Drag {
  readonly pointerId: number;
  readonly offset: Point;
}

const MIN_VISIBLE_EDGE_PX = 60;

export class ScriptWindowLayer {
  readonly #wasm: WasmLoader;
  readonly #frames = new Set<ScriptWindowFrame>();
  /** Matches the game's `script:<program>` placement. */
  readonly #positions = new Map<string, Point>();
  #module: Promise<WebAssembly.Module> | undefined;
  #element: HTMLElement | undefined;
  #anchor: HTMLElement | undefined;
  #topIndex = 0;

  constructor(wasm: WasmLoader) {
    this.#wasm = wasm;
  }

  attach(element: HTMLElement, anchor: HTMLElement | undefined): () => void {
    this.#element = element;
    this.#anchor = anchor;
    for (const frame of this.#frames) element.append(frame.element);

    return () => {
      if (this.#element !== element) return;

      this.#element = undefined;
      this.#anchor = undefined;
    };
  }

  open(onEvent: (event: GuiEvent) => void): ScriptWindowFrame {
    this.#module ??= this.#wasm.load('script window', scriptWindowWasm);

    const frame = new ScriptWindowFrame(this, this.#module, onEvent);

    this.#frames.add(frame);
    this.#element?.append(frame.element);

    return frame;
  }

  findPosition(program: string | undefined): Point | undefined {
    return program === undefined ? undefined : this.#positions.get(program);
  }

  setPosition(program: string | undefined, position: Point): void {
    if (program === undefined) return;

    this.#positions.set(program, position);
  }

  findCenter(width: number, height: number): Point {
    const area = this.#anchor?.getBoundingClientRect() ?? {
      left: 0,
      top: 0,
      width: window.innerWidth,
      height: window.innerHeight
    };

    return ScriptWindowLayer.clamp(
      { x: area.left + (area.width - width) / 2, y: area.top + (area.height - height) / 2 },
      width
    );
  }

  /** Clamps a window so its title bar stays reachable. */
  static clamp(point: Point, width: number): Point {
    const x = Math.min(Math.max(point.x, MIN_VISIBLE_EDGE_PX - width), window.innerWidth - MIN_VISIBLE_EDGE_PX);
    const y = Math.min(Math.max(point.y, 0), window.innerHeight - MIN_VISIBLE_EDGE_PX);

    return { x, y };
  }

  raise(frame: ScriptWindowFrame): void {
    this.#topIndex += 1;
    frame.element.style.zIndex = String(this.#topIndex);
  }

  remove(frame: ScriptWindowFrame): void {
    this.#frames.delete(frame);
  }
}

export class ScriptWindowFrame {
  readonly element: HTMLDivElement;
  readonly #layer: ScriptWindowLayer;
  readonly #mount: ScriptWindowMount;
  #program: string | undefined;
  #isPlaced = false;
  #drag: Drag | undefined;

  constructor(layer: ScriptWindowLayer, module: Promise<WebAssembly.Module>, onEvent: (event: GuiEvent) => void) {
    this.#layer = layer;
    this.element = document.createElement('div');
    this.element.className = 'script-window-frame';
    this.element.setAttribute('role', 'dialog');
    this.#mount = mount(this.element, { wasm: module, onEvent });
    this.#listen();
    layer.raise(this);
  }

  apply(batch: GuiBatch): void {
    for (const op of batch.ops) {
      if (!(op instanceof GuiOp.CreateWindow)) continue;

      this.#program = op.program;
      this.#isPlaced = false;
      this.element.setAttribute('aria-label', op.title);
    }

    this.#mount.apply(
      new ApplyGuiOps({ ops: [...batch.ops], censor: batch.censor.length === 0 ? undefined : [...batch.censor] })
    );
    void this.#mount.ready.then(() => this.#place());
  }

  close(): void {
    this.#mount.dispose();
    this.element.remove();
    this.#layer.remove(this);
  }

  #place(): void {
    const bounds = this.#mount.getDisplayList()?.bounds;

    if (this.#isPlaced || bounds === undefined) return;

    this.#isPlaced = true;
    this.#moveTo(this.#layer.findPosition(this.#program) ?? this.#layer.findCenter(bounds.width, bounds.height));
  }

  #moveTo(point: Point): void {
    this.element.style.left = `${point.x}px`;
    this.element.style.top = `${point.y}px`;
  }

  /** The renderer's canvas captures the pointer, so its moves reach the frame too. */
  #listen(): void {
    const element = this.element;

    element.addEventListener('pointerdown', (event) => {
      this.#layer.raise(this);

      if (event.button !== 0 || this.#findPart(event)?.kind !== 'title') return;

      const area = element.getBoundingClientRect();

      this.#drag = {
        pointerId: event.pointerId,
        offset: { x: event.clientX - area.left, y: event.clientY - area.top }
      };
    });
    element.addEventListener('pointermove', (event) => {
      const drag = this.#drag;

      if (drag === undefined || drag.pointerId !== event.pointerId) return;

      this.#moveTo(
        ScriptWindowLayer.clamp(
          { x: event.clientX - drag.offset.x, y: event.clientY - drag.offset.y },
          element.offsetWidth
        )
      );
    });

    const endDrag = (event: PointerEvent) => {
      if (this.#drag?.pointerId !== event.pointerId) return;

      this.#drag = undefined;
      this.#layer.setPosition(this.#program, { x: element.offsetLeft, y: element.offsetTop });
    };

    element.addEventListener('pointerup', endDrag);
    element.addEventListener('pointercancel', endDrag);
  }

  /** Window units; later regions are on top. */
  #findPart(event: PointerEvent): HitPart | undefined {
    const list = this.#mount.getDisplayList();

    if (list === undefined) return undefined;

    const area = this.element.getBoundingClientRect();
    const x = event.clientX - area.left + list.bounds.x;
    const y = event.clientY - area.top + list.bounds.y;

    return [...list.regions]
      .reverse()
      .find(({ rect }) => x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height)?.part;
  }
}

export interface ScriptWindowLayerConfiguration {
  readonly layer: ScriptWindowLayer;
  readonly anchor: { readonly current: HTMLElement | null };
}

export function ScriptWindowLayerView({ layer, anchor }: ScriptWindowLayerConfiguration) {
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (ref.current === null) return undefined;

    return layer.attach(ref.current, anchor.current ?? undefined);
  }, [layer]);

  return <div class="script-window-layer" ref={ref} />;
}
