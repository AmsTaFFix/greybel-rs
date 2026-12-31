import { Paint, type Image, type PageChannel, type Viewport } from '../terminal.client.generated.js';
import type { Region } from '../terminal.client.generated.js';
import { REGION_BAR_COLOR, REGION_BAR_HEIGHT, getRegionBarLayout } from '../region-bar.js';
import type { TerminalPainter } from './terminal.js';

/** For pages without WebGL2, such as virtual machines, remote desktops and blocklisted graphics drivers. */
export class CanvasPainter implements TerminalPainter {
  readonly #canvas: HTMLCanvasElement;
  readonly #context: CanvasRenderingContext2D;

  private constructor(canvas: HTMLCanvasElement, context: CanvasRenderingContext2D) {
    this.#canvas = canvas;
    this.#context = context;
  }

  static create(canvas: HTMLCanvasElement): CanvasPainter | undefined {
    const context = canvas.getContext('2d', { alpha: false });

    return context === null ? undefined : new CanvasPainter(canvas, context);
  }

  async paint(view: PageChannel, viewport: Viewport.Fields): Promise<Image> {
    const image = await view.send(new Paint(viewport));
    const pixels = new ImageData(new Uint8ClampedArray(image.rgba), image.width, image.height);

    this.#canvas.width = image.width;
    this.#canvas.height = image.height;
    this.#context.putImageData(pixels, 0, 0);
    if (image.placements.length > 0 && image.region !== undefined) this.#paintRegionBar(image.region, viewport);

    return image;
  }

  delete(): void {}

  #paintRegionBar(region: Region, { width, pixelRatio }: Viewport.Fields): void {
    const { left, top, width: barWidth } = getRegionBarLayout(region, width);
    const { r, g, b } = REGION_BAR_COLOR;
    const x = Math.round(left * pixelRatio);
    const y = Math.round(top * pixelRatio);

    this.#context.fillStyle = `rgb(${r}, ${g}, ${b})`;
    this.#context.fillRect(
      x,
      y,
      Math.round((left + barWidth) * pixelRatio) - x,
      Math.round((top + REGION_BAR_HEIGHT) * pixelRatio) - y
    );
  }
}
