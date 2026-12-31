import type { EditorPage } from './editor-page.js';

export const TERMINAL_EXTENSION_PROGRAM = [
  '#import greybel from "greybel:util"',
  '#import scene from "greybel:scene"',
  '#import term from "greybel:terminal"',
  'print("available " + greybel.init)',
  'size = term.size',
  'print("size " + size.width + "x" + size.height)',
  'term.dock(term.DockSide.Bottom)',
  'view = scene.Scene.create(20, 20, 2, 2, 4, "00ff00")',
  'view.show',
  'textSize = term.text_size',
  'print("text size " + textSize.width + "x" + textSize.height)',
  'print("replace me")',
  'term.replace_line(0, "replaced")'
].join('\n');

async function readCanvasImage(editor: EditorPage): Promise<string> {
  const bars = editor.page.locator('.terminals .region-bar');

  await bars.evaluateAll((elements) =>
    elements.forEach((element) => ((element as HTMLElement).style.visibility = 'hidden'))
  );

  try {
    return (await editor.page.locator('.terminals canvas.terminal').screenshot()).toString('base64');
  } finally {
    await bars.evaluateAll((elements) =>
      elements.forEach((element) => ((element as HTMLElement).style.visibility = ''))
    );
  }
}

export async function readPixel(editor: EditorPage, x: number, y: number): Promise<number[]> {
  return editor.page.evaluate(
    async ({ image, x, y }) => {
      const element = document.createElement('img');

      element.src = `data:image/png;base64,${image}`;
      await element.decode();

      const context = new OffscreenCanvas(element.width, element.height).getContext('2d')!;

      context.drawImage(element, 0, 0);

      return Array.from(context.getImageData(x, y, 1, 1).data);
    },
    { image: await readCanvasImage(editor), x, y }
  );
}

/** Terminal background and region-bar colors (`REGION_BAR_COLOR` in greyhack-terminal-web). */
const NON_TEXT_COLORS = [
  [4, 8, 26],
  [22, 22, 22]
];

export async function readLastTextRow(editor: EditorPage, bottom: number): Promise<number> {
  return editor.page.evaluate(
    async ({ image, bottom, colors }) => {
      const element = document.createElement('img');

      element.src = `data:image/png;base64,${image}`;
      await element.decode();

      const context = new OffscreenCanvas(element.width, element.height).getContext('2d')!;

      context.drawImage(element, 0, 0);

      const { data } = context.getImageData(0, 0, 100, bottom);

      for (let y = bottom - 1; y >= 0; y--) {
        for (let x = 0; x < 100; x++) {
          const index = (y * 100 + x) * 4;

          const isText = colors.every(
            ([r, g, b]) => data[index] !== r || data[index + 1] !== g || data[index + 2] !== b
          );

          if (isText) return y;
        }
      }

      return -1;
    },
    { image: await readCanvasImage(editor), bottom, colors: NON_TEXT_COLORS }
  );
}
