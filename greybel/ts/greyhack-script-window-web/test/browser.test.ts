import { describe, expect, it } from 'vitest';

import { findWidgetCentre, openPage, readPixel, showForm } from './support/browser.js';

const CLICK = 0;
const SUBMIT = 2;

describe('a mounted window', () => {
  it("should paint the game's ops once the window shows", async () => {
    const page = await openPage();

    await showForm(page);

    const size = await page.locator('canvas').evaluate((canvas: HTMLCanvasElement) => [canvas.width, canvas.height]);
    // The title bar's middle, under the dialog's 8 pixel glow.
    const title = await readPixel(page, 158, 25);

    expect(size).toEqual([316, 216]);
    expect(title.slice(0, 3).every((channel) => channel < 64)).toBe(true);
    expect(title[3]).toBe(255);
  });

  it('should edit a field in a native input and submit it with Enter', async () => {
    const page = await openPage();

    await showForm(page);
    await page.keyboard.press('Tab');

    const input = page.locator('#host input');

    await expect.poll(() => input.evaluate((field) => field === document.activeElement)).toBe(true);
    expect(await input.inputValue()).toBe('bob');

    await page.keyboard.press('End');
    await page.keyboard.type('!');
    await page.keyboard.press('Enter');

    await expect
      .poll(() => page.evaluate(() => window.windowEvents))
      .toEqual([{ window: 4, id: 'name', kind: SUBMIT, values: { name: 'bob!' } }]);
  });

  it('should give the typed values before any event sends them', async () => {
    const page = await openPage();

    await showForm(page);
    await page.keyboard.press('Tab');
    await page.keyboard.press('End');
    await page.keyboard.type('!');

    await expect.poll(() => page.evaluate(() => window.scriptWindow.getValues())).toEqual({ name: 'bob!' });
    expect(await page.evaluate(() => window.windowEvents)).toEqual([]);
  });

  it('should click a button through the core', async () => {
    const page = await openPage();

    await showForm(page);

    const { x, y } = await findWidgetCentre(page, 'ok');

    await page.mouse.click(x, y);

    await expect
      .poll(() => page.evaluate(() => window.windowEvents))
      .toEqual([{ window: 4, id: 'ok', kind: CLICK, values: { name: 'bob' } }]);
  });
});
