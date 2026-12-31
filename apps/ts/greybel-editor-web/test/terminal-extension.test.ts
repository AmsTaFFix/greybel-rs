import { describe, expect, it } from 'vitest';

import { EditorPage } from './support/editor-page.js';
import { TERMINAL_EXTENSION_PROGRAM, readLastTextRow, readPixel } from './support/terminal-extension.js';

describe('the terminal extension', () => {
  it('should report availability and size, draw scene placements and replace text', async () => {
    const editor = await EditorPage.open(TERMINAL_EXTENSION_PROGRAM);
    const { page } = editor;
    const canvas = page.locator('.terminals canvas.terminal');
    const size = await canvas.evaluate((element) => ({ width: element.clientWidth, height: element.clientHeight }));

    await page.locator('button.run').click();
    await expect.poll(() => editor.getTerminalText()).toContain('replaced');
    await expect.poll(() => page.locator('button.run').isEnabled()).toBe(true);

    const text = await editor.getTerminalText();

    expect(text).toContain('available 1');
    expect(text).toContain(`size ${size.width}x${size.height}`);
    expect(text).toContain(`text size ${size.width}x${size.height - 44}`);
    expect(text).not.toContain('replace me');
    expect(text).not.toContain('\x1b]gb;');

    await expect.poll(() => readPixel(editor, 20, size.height - 8)).toEqual([0, 255, 0, 255]);
  });

  it('should give the text area the collapsed region and take it back on expand', async () => {
    const editor = await EditorPage.open(
      `${TERMINAL_EXTENSION_PROGRAM}\nfor line in range(1, 30)\n\tprint("line " + line)\nend for`
    );
    const { page } = editor;
    const canvas = page.locator('.terminals canvas.terminal');
    const toggle = page.locator('.terminals .region-bar button');
    const size = await canvas.evaluate((element) => ({ width: element.clientWidth, height: element.clientHeight }));

    await page.locator('button.run').click();
    await expect.poll(() => editor.getTerminalText()).toContain('line 30');
    await expect.poll(() => page.locator('button.run').isEnabled()).toBe(true);
    await expect.poll(() => readLastTextRow(editor, size.height - 16)).toBeLessThan(size.height - 44);

    const lastRow = await readLastTextRow(editor, size.height - 16);

    await toggle.click();
    await expect.poll(() => readLastTextRow(editor, size.height - 16)).toBe(lastRow + 28);
    await toggle.click();
    await expect.poll(() => readLastTextRow(editor, size.height - 16)).toBe(lastRow);
  });

  it('should collapse the run panel region without changing the program terminal size', async () => {
    const editor = await EditorPage.open(TERMINAL_EXTENSION_PROGRAM);
    const { page } = editor;
    const canvas = page.locator('.terminals canvas.terminal');
    const bar = page.locator('.terminals .region-bar');

    expect(await bar.count()).toBe(0);
    await page.locator('button.run').click();
    await expect.poll(() => editor.getTerminalText()).toContain('replaced');
    await expect.poll(() => page.locator('button.run').isEnabled()).toBe(true);
    await expect.poll(() => bar.count()).toBe(1);

    const text = await editor.getTerminalText();
    const canvasBox = await canvas.boundingBox();
    const barBox = await bar.boundingBox();
    const size = await canvas.evaluate((element) => ({ width: element.clientWidth, height: element.clientHeight }));
    const toggle = bar.locator('button');

    expect(canvasBox).not.toBeNull();
    expect(barBox?.y).toBe(canvasBox!.y + canvasBox!.height - 44);
    expect(await toggle.getAttribute('aria-expanded')).toBe('true');
    expect(await toggle.getAttribute('title')).toBe('Collapse region');
    await toggle.click();
    await expect.poll(() => toggle.getAttribute('aria-expanded')).toBe('false');
    expect(await toggle.getAttribute('title')).toBe('Expand region');
    await expect.poll(async () => (await bar.boundingBox())?.y).toBe(canvasBox!.y + canvasBox!.height - 16);
    expect(await canvas.evaluate((element) => ({ width: element.clientWidth, height: element.clientHeight }))).toEqual(
      size
    );
    expect(await editor.getTerminalText()).toBe(text);
    await toggle.click();
    await expect.poll(() => toggle.getAttribute('aria-expanded')).toBe('true');
    await expect.poll(async () => (await bar.boundingBox())?.y).toBe(barBox?.y);
    expect(await editor.getTerminalText()).toBe(text);
  });

  it("should place a scene at the program's negative position as the game does", async () => {
    const editor = await EditorPage.open(
      [
        '#import greybel from "greybel:util"',
        '#import scene from "greybel:scene"',
        'print("available " + greybel.init)',
        'view = scene.Scene.create(-4, -4, 2, 2, 4, "00ff00")',
        'view.show'
      ].join('\n')
    );

    await editor.page.locator('button.run').click();
    await expect.poll(() => editor.page.locator('button.run').isEnabled()).toBe(true);
    await expect.poll(() => readPixel(editor, 1, 1)).toEqual([0, 255, 0, 255]);
    expect(await readPixel(editor, 6, 1)).not.toEqual([0, 255, 0, 255]);
  });

  it('should center the default terminal of a run that started with its canvas hidden', async () => {
    const editor = await EditorPage.open(
      [
        '#import greybel from "greybel:util"',
        '#import scene from "greybel:scene"',
        '#import term from "greybel:terminal"',
        'print("available " + greybel.init)',
        'size = term.size',
        'view = scene.Scene.create(size.width / 2 - 4, 296, 2, 2, 4, "00ff00")',
        'view.show',
        'print("size " + size.width + "x" + size.height)'
      ].join('\n')
    );
    const { page } = editor;
    const canvas = page.locator('.terminals canvas.terminal');

    await canvas.evaluate((element) => (element.style.display = 'none'));
    await page.locator('button.run').click();
    await expect.poll(() => page.locator('button.run').isEnabled()).toBe(true);
    await canvas.evaluate((element) => (element.style.display = ''));
    await expect.poll(() => editor.getTerminalText()).toContain('size 1000x600');

    const size = await canvas.evaluate((element) => ({ width: element.clientWidth, height: element.clientHeight }));
    const left = Math.floor((size.width - 1000) / 2) + 496;
    const top = (size.height >= 600 ? Math.floor((size.height - 600) / 2) : size.height - 600) + 296;

    await expect.poll(() => readPixel(editor, left + 1, top + 1)).toEqual([0, 255, 0, 255]);
    expect(await readPixel(editor, left + 6, top + 1)).toEqual([0, 255, 0, 255]);
    expect(await readPixel(editor, left - 2, top + 1)).not.toEqual([0, 255, 0, 255]);
    expect(await readPixel(editor, left + 10, top + 1)).not.toEqual([0, 255, 0, 255]);
  });
});
