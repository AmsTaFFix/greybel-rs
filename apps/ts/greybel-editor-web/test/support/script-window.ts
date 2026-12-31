import type { Locator, Page } from 'playwright';
import { expect } from 'vitest';

import { EditorPage } from './editor-page.js';

interface Rect {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
}

interface Region {
  readonly rect: Rect;
  readonly part: { readonly kind: string; readonly id?: string };
}

interface DisplayList {
  readonly bounds: Rect;
  readonly regions: readonly Region[];
}

declare global {
  interface Window {
    scriptWindowList: DisplayList | undefined;
  }
}

export class ScriptWindowPage {
  readonly editor: EditorPage;

  private constructor(editor: EditorPage) {
    this.editor = editor;
  }

  static async open(code: string): Promise<ScriptWindowPage> {
    const editor = await EditorPage.open(code, async (page) => {
      await page.addInitScript(() => {
        const parse = JSON.parse;

        JSON.parse = function (text: string, reviver?: (key: string, value: unknown) => unknown): unknown {
          const value: unknown = parse.call(this, text, reviver);

          if (typeof value === 'object' && value !== null && 'regions' in value && 'bounds' in value) {
            window.scriptWindowList = value as DisplayList;
          }

          return value;
        };
      });
    });

    return new ScriptWindowPage(editor);
  }

  get page(): Page {
    return this.editor.page;
  }

  get canvas(): Locator {
    return this.page.locator('.script-window-layer .script-window-frame canvas');
  }

  get frames(): Locator {
    return this.page.locator('.script-window-layer .script-window-frame');
  }

  async run(): Promise<void> {
    await this.page.locator('button.run').click();
    await this.canvas.waitFor();
  }

  /** Page pixels; later hit regions are on top. */
  async findCentre(kind: string, id?: string): Promise<{ x: number; y: number }> {
    const area = await this.canvas.boundingBox();
    const region = await this.page.evaluate(
      ({ kind, id }) => {
        const list = window.scriptWindowList;
        const hit = [...(list?.regions ?? [])]
          .reverse()
          .find(({ part }) => part.kind === kind && (id === undefined || part.id === id));

        return list === undefined || hit === undefined ? undefined : { rect: hit.rect, bounds: list.bounds };
      },
      { kind, id }
    );

    if (area === null || region === undefined) throw new Error(`the window shows no ${id ?? kind}`);

    return {
      x: area.x + region.rect.x + region.rect.width / 2 - region.bounds.x,
      y: area.y + region.rect.y + region.rect.height / 2 - region.bounds.y
    };
  }

  /** The canvas can still move after it appears, so a click waits until two reads give the same position. */
  async waitForPlacement(): Promise<void> {
    let previous = '';

    await expect
      .poll(async () => {
        const current = JSON.stringify(await this.canvas.boundingBox());
        const isSettled = current === previous;

        previous = current;

        return isSettled;
      })
      .toBe(true);
  }

  async click(kind: string, id?: string): Promise<void> {
    await this.waitForPlacement();

    const { x, y } = await this.findCentre(kind, id);

    await this.page.mouse.click(x, y);
  }
}
