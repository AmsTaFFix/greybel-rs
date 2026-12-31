import type { Image, PageChannel, Scene, Viewport } from '../terminal.client.generated.js';

export interface TerminalPainter {
  paint(view: PageChannel, viewport: Viewport.Fields): Promise<Scene | Image>;

  delete(): void;
}
