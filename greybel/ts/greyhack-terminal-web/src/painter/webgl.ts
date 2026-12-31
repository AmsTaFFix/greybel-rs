import { Draw, Textures, type PageChannel, type Scene, type Viewport } from '../terminal.client.generated.js';
import { WebGlRenderer } from '../webgl/renderer.js';
import type { TerminalPainter } from './terminal.js';

/** As the game's TextMesh Pro does. */
export class WebGlPainter implements TerminalPainter {
  readonly #canvas: HTMLCanvasElement;
  readonly #renderer: WebGlRenderer;
  readonly #textures: Promise<void>;

  private constructor(canvas: HTMLCanvasElement, gl: WebGL2RenderingContext, view: PageChannel) {
    this.#canvas = canvas;
    this.#renderer = new WebGlRenderer(gl);
    this.#textures = this.#loadTextures(view);
  }

  static create(canvas: HTMLCanvasElement, view: PageChannel): WebGlPainter | undefined {
    const gl = canvas.getContext('webgl2', { alpha: false, antialias: false, premultipliedAlpha: false });

    return gl === null ? undefined : new WebGlPainter(canvas, gl, view);
  }

  async paint(view: PageChannel, viewport: Viewport.Fields): Promise<Scene> {
    const scene = await view.send(new Draw(viewport));

    await this.#textures;
    this.#canvas.width = scene.frame.width;
    this.#canvas.height = scene.frame.height;
    this.#renderer.draw(scene);

    return scene;
  }

  delete(): void {
    this.#renderer.delete();
  }

  async #loadTextures(view: PageChannel): Promise<void> {
    const { atlases, spriteSheet } = await view.send(new Textures());

    for (const { font, index, width, height, alpha } of atlases) {
      this.#renderer.setAtlas(font, index, { width, height, data: alpha });
    }

    this.#renderer.setSpriteSheet({ width: spriteSheet.width, height: spriteSheet.height, data: spriteSheet.rgba });
  }
}
