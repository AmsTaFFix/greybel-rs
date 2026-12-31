import { ClientWorkerDriver, type WorkerHost, type WorkerLike } from '@typeport/duplex-client-driver-worker';
import { Role } from '@typeport/duplex-core';
import { Relay } from '@typeport/duplex-relay';
import type { Transport } from '@typeport/duplex-transport';
import { Io } from 'greybel-io-web';

import { REGION_BAR_HEIGHT, getRegionBarLayout } from './region-bar.js';
import {
  LineLimits,
  PageChannel,
  PageRouter,
  Scroll,
  SetRegionCollapse,
  SetLineLimits,
  SetTerminalSize,
  TerminalSize,
  type Image,
  type Redraw,
  type Scene,
  type ScreenText
} from './terminal.client.generated.js';
import { CanvasPainter } from './painter/canvas.js';
import type { TerminalPainter } from './painter/terminal.js';
import { WebGlPainter } from './painter/webgl.js';
import { RenderError } from './webgl/render-error.js';

export class TerminalPage {
  readonly #canvas: HTMLCanvasElement;
  readonly #painter: TerminalPainter;
  readonly #host: WorkerHost<{ view: PageChannel }>;
  readonly #resizeObserver: ResizeObserver;
  readonly #regionBar = document.createElement('div');
  readonly #regionToggle = document.createElement('button');
  readonly #regionIcon = document.createElement('span');
  readonly #regionDot = document.createElement('span');
  readonly #canvasVisibilityObserver = new MutationObserver(() => this.#updateRegionBar());

  #isRegionCollapsed = false;
  #hasFrameUpdate = false;
  #drawListeners: ((frame: Scene | Image) => void)[] = [];
  #textListeners: ((text: string) => void)[] = [];
  #regionCollapseListeners: ((isCollapsed: boolean) => void)[] = [];

  #frame: number | undefined;
  #lastFrame: Scene | Image | undefined;
  #isDrawActive = false;

  #isStale = false;
  #isClosed = false;

  readonly #onWheel = (event: WheelEvent) => {
    event.preventDefault();
    void this.#host.channels.view.send(new Scroll({ delta: event.deltaY }));
    this.#requestDraw();
  };

  readonly #onRegionToggle = () => {
    this.setRegionCollapse(!this.#isRegionCollapsed);
    for (const listener of this.#regionCollapseListeners) listener(this.#isRegionCollapsed);
  };

  constructor(canvas: HTMLCanvasElement, worker: WorkerLike, program: Transport) {
    const relay = Relay.attach(program, Io.channelId, Role.Provider);

    this.#canvas = canvas;
    this.#host = ClientWorkerDriver.connect(
      worker,
      {
        view: (transport) =>
          new PageChannel(transport, {
            routers: [
              new ViewEventRouter(
                () => this.#requestDraw(),
                (text) => {
                  for (const listener of this.#textListeners) listener(text);
                }
              )
            ]
          })
      },
      { ports: [{ channelId: Io.channelId, port: relay.port, owner: relay }] }
    );

    const painter = WebGlPainter.create(canvas, this.#host.channels.view) ?? CanvasPainter.create(canvas);

    if (painter === undefined) {
      this.#host.close();
      throw new RenderError('the canvas has neither a WebGL2 nor a 2D context');
    }

    this.#painter = painter;
    this.#resizeObserver = new ResizeObserver(() => this.#requestDraw());
    this.#resizeObserver.observe(canvas);
    this.#canvasVisibilityObserver.observe(canvas, { attributes: true, attributeFilter: ['hidden'] });
    canvas.addEventListener('wheel', this.#onWheel, { passive: false });
    this.#configureRegionBar();
    this.#requestDraw();
  }

  /** `undefined` splits them as the game does. */
  setLineLimits(limits: LineLimits.Fields | undefined): void {
    void this.#host.channels.view.send(
      new SetLineLimits({ limits: limits === undefined ? undefined : new LineLimits(limits) })
    );
  }

  /** `undefined` uses the canvas size; otherwise the canvas centers and clips the terminal. */
  setTerminalSize(size: TerminalSize.Fields | undefined): void {
    void this.#host.channels.view.send(
      new SetTerminalSize({ size: size === undefined ? undefined : new TerminalSize(size) })
    );
  }

  get isRegionCollapsed(): boolean {
    return this.#isRegionCollapsed;
  }

  setRegionCollapse(isCollapsed: boolean): void {
    if (isCollapsed === this.#isRegionCollapsed) return;
    this.#isRegionCollapsed = isCollapsed;
    if (!isCollapsed) this.#hasFrameUpdate = false;
    void this.#host.channels.view.send(new SetRegionCollapse({ isCollapsed }));
    this.#updateRegionBar();
    this.#requestDraw();
  }

  addRegionCollapseListener(listener: (isCollapsed: boolean) => void): void {
    this.#regionCollapseListeners.push(listener);
  }

  /** Without the terminal extension's command lines. */
  addTextListener(listener: (text: string) => void): void {
    this.#textListeners.push(listener);
  }

  /** Resolves with the next draw that starts after this call. */
  awaitDraw(): Promise<Scene | Image> {
    return new Promise((resolve) => this.#drawListeners.push(resolve));
  }

  redraw(): Promise<Scene | Image> {
    const draw = this.awaitDraw();

    this.#requestDraw();

    return draw;
  }

  getFrame(): Scene | Image | undefined {
    return this.#lastFrame;
  }

  close(): void {
    if (this.#isClosed) return;
    this.#isClosed = true;
    if (this.#frame !== undefined) cancelAnimationFrame(this.#frame);
    this.#resizeObserver.disconnect();
    this.#canvasVisibilityObserver.disconnect();
    this.#canvas.removeEventListener('wheel', this.#onWheel);
    this.#regionBar.remove();
    this.#host.close();
    this.#painter.delete();
  }

  #configureRegionBar(): void {
    this.#regionBar.className = 'region-bar';
    Object.assign(this.#regionBar.style, {
      position: 'absolute',
      zIndex: '1',
      boxSizing: 'border-box',
      height: `${REGION_BAR_HEIGHT}px`,
      alignItems: 'center',
      justifyContent: 'center',
      color: '#e9e9e9'
    });
    this.#regionToggle.type = 'button';
    Object.assign(this.#regionToggle.style, {
      width: '100%',
      height: '100%',
      padding: '0',
      border: '0',
      background: 'transparent',
      color: 'inherit',
      cursor: 'pointer'
    });
    this.#regionToggle.addEventListener('click', this.#onRegionToggle);
    this.#regionIcon.setAttribute('aria-hidden', 'true');
    this.#regionDot.className = 'region-update-dot';
    this.#regionDot.setAttribute('aria-hidden', 'true');
    this.#regionDot.hidden = true;
    Object.assign(this.#regionDot.style, {
      position: 'absolute',
      top: '5px',
      right: '6px',
      width: '6px',
      height: '6px',
      borderRadius: '50%',
      background: '#ff0000',
      pointerEvents: 'none'
    });
    this.#regionToggle.append(this.#regionIcon);
    this.#regionBar.append(this.#regionToggle, this.#regionDot);
  }

  #updateRegionBar(): void {
    const region = this.#lastFrame?.placements.length === 0 ? undefined : this.#lastFrame?.region;

    if (region === undefined || region === null) {
      this.#hasFrameUpdate = false;
      this.#regionBar.remove();

      return;
    }

    const parent = this.#canvas.parentElement;

    if (parent === null) return;
    if (!this.#regionBar.isConnected) {
      if (getComputedStyle(parent).position === 'static') parent.style.position = 'relative';
      this.#canvas.after(this.#regionBar);
    }

    const { left, top, width, isRegionAbove } = getRegionBarLayout(region, this.#canvas.clientWidth);
    const isUp = isRegionAbove ? !this.#isRegionCollapsed : this.#isRegionCollapsed;
    const title = this.#isRegionCollapsed ? 'Expand region' : 'Collapse region';

    this.#regionBar.style.display = this.#canvas.hidden ? 'none' : 'flex';
    this.#regionBar.style.left = `${this.#canvas.offsetLeft + left}px`;
    this.#regionBar.style.top = `${this.#canvas.offsetTop + top}px`;
    this.#regionBar.style.width = `${width}px`;
    this.#regionToggle.title = title;
    this.#regionToggle.setAttribute('aria-label', title);
    this.#regionToggle.setAttribute('aria-expanded', String(!this.#isRegionCollapsed));
    this.#regionIcon.className = `codicon codicon-chevron-${isUp ? 'up' : 'down'}`;
    this.#regionDot.hidden = !this.#isRegionCollapsed || !this.#hasFrameUpdate;
  }

  #requestDraw(): void {
    if (this.#isClosed || this.#frame !== undefined) return;
    if (this.#isDrawActive) {
      this.#isStale = true;

      return;
    }

    this.#frame = requestAnimationFrame(() => {
      this.#frame = undefined;
      void this.#draw();
    });
  }

  async #draw(): Promise<void> {
    const listeners = this.#drawListeners;

    this.#drawListeners = [];
    this.#isDrawActive = true;
    try {
      const frame = await this.#painter.paint(this.#host.channels.view, {
        width: Math.max(this.#canvas.clientWidth, 1),
        height: Math.max(this.#canvas.clientHeight, 1),
        pixelRatio: devicePixelRatio
      });

      if (this.#isClosed) return;

      const versions = new Map(this.#lastFrame?.placements.map((placement) => [placement.id, placement.version]));

      if (
        this.#isRegionCollapsed &&
        frame.placements.some((placement) => versions.get(placement.id) !== placement.version)
      ) {
        this.#hasFrameUpdate = true;
      }

      this.#lastFrame = frame;
      this.#updateRegionBar();
      for (const listener of listeners) listener(frame);
    } catch (error) {
      if (this.#isClosed) return;
      console.error('greyhack-terminal-web:', error);
    } finally {
      this.#isDrawActive = false;
      if (this.#isStale) {
        this.#isStale = false;
        this.#requestDraw();
      }
    }
  }
}

class ViewEventRouter extends PageRouter {
  readonly #redraw: () => void;
  readonly #showText: (text: string) => void;

  constructor(redraw: () => void, showText: (text: string) => void) {
    super();
    this.#redraw = redraw;
    this.#showText = showText;
  }

  override handleRedraw(_message: Redraw): void {
    this.#redraw();
  }

  override handleScreenText(message: ScreenText): void {
    this.#showText(message.text);
  }
}
