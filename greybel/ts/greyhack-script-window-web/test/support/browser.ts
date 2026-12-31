import { readFileSync } from 'node:fs';

import { chromium, type Page } from 'playwright';
import { onTestFinished } from 'vitest';

import type * as bundle from '../../src/index.js';

const SCRIPT = new URL('../../dist-test/index.iife.js', import.meta.url);
const WASM = new URL('../../dist-test/greyhack-script-window-web.wasm', import.meta.url);

const FORM_OPS = JSON.stringify([
  { op: 0, window: 4, text: 'Form', program: 'ask', width: 300, height: 200 },
  { op: 1, window: 4, id: 'name', widget: 2, value: 'bob' },
  { op: 1, window: 4, id: 'ok', widget: 1, text: 'OK' },
  { op: 3, window: 4 }
]);

export interface EventRecord {
  readonly window: number;
  readonly id: string | undefined;
  readonly kind: number;
  readonly values: Record<string, string>;
}

declare global {
  interface Window {
    greyhackScriptWindowWeb: typeof bundle;
    scriptWindow: bundle.ScriptWindowMount;
    windowEvents: EventRecord[];
  }
}

export async function openPage(): Promise<Page> {
  const browser = await chromium.launch();

  onTestFinished(() => browser.close());

  const page = await browser.newPage({ viewport: { width: 400, height: 300 }, deviceScaleFactor: 1 });

  await page.setContent('<body style="margin:0"><div id="host"></div></body>');
  await page.addScriptTag({ content: readFileSync(SCRIPT, 'utf8') });
  await page.evaluate(async (wasm) => {
    const bytes = Uint8Array.from(atob(wasm), (character) => character.charCodeAt(0));

    window.windowEvents = [];
    window.scriptWindow = window.greyhackScriptWindowWeb.mount(document.getElementById('host')!, {
      wasm: bytes,
      onEvent: ({ window: id, id: widget, kind, values }) =>
        window.windowEvents.push({ window: id, id: widget, kind, values })
    });
    await window.scriptWindow.ready;
  }, readFileSync(WASM).toString('base64'));

  return page;
}

/** Opens the form's window and waits for its first frame, which links the focus order that Tab follows. */
export async function showForm(page: Page): Promise<void> {
  await page.evaluate((ops) => window.scriptWindow.applyGame(ops), FORM_OPS);
  await page.evaluate(() => new Promise(requestAnimationFrame));
}

/** The centre of a widget's hit region, in page pixels. */
export async function findWidgetCentre(page: Page, id: string): Promise<{ x: number; y: number }> {
  return page.evaluate((widget) => {
    const list = window.scriptWindow.getDisplayList()!;
    const region = [...list.regions].reverse().find(({ part }) => part.kind === 'widget' && part.id === widget)!;

    return {
      x: region.rect.x + region.rect.width / 2 - list.bounds.x,
      y: region.rect.y + region.rect.height / 2 - list.bounds.y
    };
  }, id);
}

export async function readPixel(page: Page, x: number, y: number): Promise<number[]> {
  return page.evaluate(
    ({ x, y }) => {
      const canvas = document.querySelector('canvas')!;

      return [...canvas.getContext('2d')!.getImageData(x, y, 1, 1).data];
    },
    { x, y }
  );
}
