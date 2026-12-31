import type { Page } from 'playwright';
import { describe, expect, it } from 'vitest';

import { WIDTH, openPage, readRecordedCase, resizeCanvas, takeScreenshot } from './support/browser.js';
import {
  SCENE_COMMANDS,
  CASE_INDICES,
  DOCK_AT_BOTTOM,
  GAME_SCENE_COMMANDS,
  LARGE_SCENE_COMMANDS,
  MEAN,
  OVER_LIMIT,
  SMALLER_SCENE_AREA,
  TINT_AND_SHOW
} from './support/terminal.js';

async function takeTerminalScreenshot(page: Page): Promise<string> {
  const bar = page.locator('.region-bar');
  const visibility = await bar.evaluate((element) => element.style.visibility);

  await bar.evaluate((element) => (element.style.visibility = 'hidden'));

  const shot = await takeScreenshot(page);

  await bar.evaluate((element, value) => (element.style.visibility = value), visibility);

  return shot;
}

async function readTerminalPixel(page: Page, x: number, y: number): Promise<number[]> {
  const shot = await takeTerminalScreenshot(page);

  return page.evaluate(({ image, x, y }) => terminalPage.readScreenshotPixel(image, x, y), { image: shot, x, y });
}

async function readTerminalTextRows(page: Page): Promise<number[]> {
  const shot = await takeScreenshot(page);

  return page.evaluate((image) => terminalPage.readTextRows(image), shot);
}

describe('the terminal', () => {
  it.each(CASE_INDICES)('should draw recorded case %i the way Unity draws it', async (index) => {
    const record = readRecordedCase(index);
    const page = await openPage(WIDTH, record.height);

    await page.evaluate((source) => terminalPage.print(source), record.source);

    const shot = await takeScreenshot(page);
    const difference = await page.evaluate(({ shot, capture }) => terminalPage.compare(shot, capture), {
      shot,
      capture: record.capture
    });

    expect(difference.mean, JSON.stringify(difference)).toBeLessThan(MEAN);
    expect(difference.overLimit, JSON.stringify(difference)).toBeLessThan(OVER_LIMIT);
  });

  it('should draw a recorded case in software the way Unity draws it when the browser has no WebGL', async () => {
    const record = readRecordedCase(0);
    const page = await openPage(WIDTH, record.height, { webgl: false });

    expect(await page.evaluate(() => document.createElement('canvas').getContext('webgl2'))).toBeNull();
    await page.evaluate((source) => terminalPage.print(source), record.source);

    const shot = await takeScreenshot(page);
    const difference = await page.evaluate(({ shot, capture }) => terminalPage.compare(shot, capture), {
      shot,
      capture: record.capture
    });

    expect(difference.mean, JSON.stringify(difference)).toBeLessThan(MEAN);
    expect(difference.overLimit, JSON.stringify(difference)).toBeLessThan(OVER_LIMIT);
  });

  it.each([true, false])('should carry and draw scene placements beside text (WebGL: %s)', async (webgl) => {
    const page = await openPage(20, 60, { webgl, pixelRatio: 2 });

    await page.evaluate((source) => terminalPage.drawOutput(source), SCENE_COMMANDS);

    await expect
      .poll(() => page.evaluate(() => terminalPage.getPlacementDescription()))
      .toEqual({
        id: 1,
        version: 1,
        x: 3,
        y: 4,
        width: 2,
        height: 1,
        scale: 1.5,
        rgba: [255, 0, 0, 255, 0, 255, 0, 255]
      });
    await expect
      .poll(() => page.evaluate(() => terminalPage.getRegionDescription()))
      .toEqual({
        y: 0,
        width: 20,
        height: 5.5,
        textY: 21.5,
        textHeight: 38.5
      });

    if (webgl) {
      const shot = await takeScreenshot(page);

      expect(await page.evaluate((image) => terminalPage.readScreenshotPixel(image, 6, 8), shot)).toEqual([
        255, 0, 0, 255
      ]);
      expect(await page.evaluate((image) => terminalPage.readScreenshotPixel(image, 9, 8), shot)).toEqual([
        0, 255, 0, 255
      ]);
    } else {
      expect(await page.evaluate(() => terminalPage.readPixel(6, 8))).toEqual([255, 0, 0, 255]);
      expect(await page.evaluate(() => terminalPage.readPixel(9, 8))).toEqual([0, 255, 0, 255]);
    }

    await page.evaluate((source) => terminalPage.drawOutput(source), DOCK_AT_BOTTOM);
    await expect
      .poll(() => page.evaluate(() => terminalPage.getRegionDescription()))
      .toEqual({
        y: 54.5,
        width: 20,
        height: 5.5,
        textY: 0,
        textHeight: 38.5
      });

    if (webgl) {
      const shot = await takeScreenshot(page);

      expect(await page.evaluate((image) => terminalPage.readScreenshotPixel(image, 6, 117), shot)).toEqual([
        255, 0, 0, 255
      ]);
    } else {
      expect(await page.evaluate(() => terminalPage.readPixel(6, 117))).toEqual([255, 0, 0, 255]);
    }
  });

  it.each([true, false])('should collapse the region and grow the text area (WebGL: %s)', async (webgl) => {
    const page = await openPage(100, 96, { webgl });
    const canvas = page.locator('#terminal');

    expect(await page.locator('.region-bar').count()).toBe(0);
    await page.evaluate((source) => terminalPage.drawOutput(source), LARGE_SCENE_COMMANDS);
    await page.evaluate(() => terminalPage.print('<color=#ffffff>first\nsecond</color>'));

    const bar = page.locator('.region-bar');
    const toggle = bar.getByRole('button', { name: 'Collapse region' });

    expect(await bar.isVisible()).toBe(true);
    expect(await toggle.getAttribute('aria-expanded')).toBe('true');
    expect(await toggle.locator('.codicon-chevron-up').count()).toBe(1);
    expect((await bar.boundingBox())?.y).toBe(20);
    expect((await bar.boundingBox())?.height).toBe(16);
    await expect
      .poll(() => page.evaluate(() => terminalPage.getRegionDescription()))
      .toMatchObject({
        textY: 36,
        textHeight: 60
      });

    const size = await canvas.evaluate((element) => ({ width: element.clientWidth, height: element.clientHeight }));
    const textRows = await readTerminalTextRows(page);

    expect(await readTerminalPixel(page, 6, 8)).toEqual([255, 0, 0, 255]);
    await page.evaluate(() => terminalPage.expectDraw());
    await toggle.click();
    await page.evaluate(() => terminalPage.awaitDraw());

    const expandToggle = bar.getByRole('button', { name: 'Expand region' });

    expect(await expandToggle.getAttribute('aria-expanded')).toBe('false');
    expect(await expandToggle.locator('.codicon-chevron-down').count()).toBe(1);
    expect((await bar.boundingBox())?.y).toBe(0);
    expect(await canvas.evaluate((element) => ({ width: element.clientWidth, height: element.clientHeight }))).toEqual(
      size
    );
    expect(await readTerminalPixel(page, 6, 8)).toEqual([22, 22, 22, 255]);

    const collapseTextRows = await readTerminalTextRows(page);

    expect(textRows[0]).toBe(44);
    expect(collapseTextRows[0]).toBe(32);
    await expect
      .poll(() => page.evaluate(() => terminalPage.getRegionDescription()))
      .toMatchObject({
        height: 0,
        textY: 16,
        textHeight: 80
      });

    await page.evaluate(() => terminalPage.expectDraw());
    await expandToggle.click();
    await page.evaluate(() => terminalPage.awaitDraw());
    expect(await bar.getByRole('button', { name: 'Collapse region' }).getAttribute('aria-expanded')).toBe('true');
    expect(await readTerminalPixel(page, 6, 8)).toEqual([255, 0, 0, 255]);
    expect(await readTerminalTextRows(page)).toEqual(textRows);

    await page.evaluate((source) => terminalPage.drawOutput(source), DOCK_AT_BOTTOM);

    const bottomBar = page.locator('.region-bar');

    expect((await bottomBar.boundingBox())?.y).toBe(60);
    expect(await bottomBar.locator('.codicon-chevron-down').count()).toBe(1);
    await page.evaluate(() => terminalPage.expectDraw());
    await bottomBar.getByRole('button', { name: 'Collapse region' }).click();
    await page.evaluate(() => terminalPage.awaitDraw());
    expect((await bottomBar.boundingBox())?.y).toBe(80);
    expect(await bottomBar.locator('.codicon-chevron-up').count()).toBe(1);
    expect(await readTerminalPixel(page, 6, 80)).toEqual([22, 22, 22, 255]);
  });

  it.each([true, false])(
    'should give the text area the collapsed region and its bar to the edge, and take it back on expand (WebGL: %s)',
    async (webgl) => {
      const page = await openPage(100, 120, { webgl });
      const bar = page.locator('.region-bar');

      await page.evaluate((source) => terminalPage.drawOutput(source), LARGE_SCENE_COMMANDS);
      await page.evaluate(() =>
        terminalPage.print(Array.from({ length: 12 }, (_, line) => `<color=#ffffff>${line}</color>`).join('\n'))
      );

      const textRows = await readTerminalTextRows(page);

      expect(textRows[0]).toBeGreaterThanOrEqual(36);
      await page.evaluate(() => terminalPage.expectDraw());
      await bar.getByRole('button', { name: 'Collapse region' }).click();
      await page.evaluate(() => terminalPage.awaitDraw());

      const collapseTextRows = await readTerminalTextRows(page);

      expect(collapseTextRows.at(-1)).toBe(textRows.at(-1));
      expect(collapseTextRows[0]).toBeLessThan(36);
      expect(collapseTextRows[0]).toBeGreaterThanOrEqual(16);
      await page.evaluate(() => terminalPage.expectDraw());
      await bar.getByRole('button', { name: 'Expand region' }).click();
      await page.evaluate(() => terminalPage.awaitDraw());
      expect(await readTerminalTextRows(page)).toEqual(textRows);
    }
  );

  it('should collapse the region for the page and report only the collapses of its bar', async () => {
    const page = await openPage(100, 96);
    const bar = page.locator('.region-bar');

    await page.evaluate(() => terminalPage.observeRegionCollapse());
    await page.evaluate((source) => terminalPage.drawOutput(source), LARGE_SCENE_COMMANDS);
    await page.evaluate(() => terminalPage.expectDraw());
    await page.evaluate(() => terminalPage.setRegionCollapse(true));
    await page.evaluate(() => terminalPage.awaitDraw());
    expect(await bar.getByRole('button', { name: 'Expand region' }).getAttribute('aria-expanded')).toBe('false');
    expect(await readTerminalPixel(page, 6, 8)).toEqual([22, 22, 22, 255]);
    await bar.getByRole('button', { name: 'Expand region' }).click();
    await bar.getByRole('button', { name: 'Collapse region' }).click();
    expect(await page.evaluate(() => terminalPage.getRegionCollapseEvents())).toEqual([false, true]);
  });

  it.each([true, false])(
    'should center a terminal smaller than the canvas with equal margins (WebGL: %s)',
    async (webgl) => {
      const page = await openPage(200, 100, { webgl });
      const bar = page.locator('.region-bar');

      await page.evaluate(() => terminalPage.setTerminalSize({ width: 100, height: 80 }));
      await page.evaluate((source) => terminalPage.drawOutput(source), LARGE_SCENE_COMMANDS);
      expect(await readTerminalPixel(page, 54, 15)).toEqual([255, 0, 0, 255]);
      expect(await readTerminalPixel(page, 70, 15)).toEqual([0, 255, 0, 255]);
      expect(await readTerminalPixel(page, 45, 15)).toEqual([4, 8, 26, 255]);
      expect(await bar.boundingBox()).toEqual({ x: 50, y: 30, width: 100, height: 16 });
    }
  );

  it.each([true, false])(
    'should cut a larger terminal equally across and at the top above a region docked at the top (WebGL: %s)',
    async (webgl) => {
      const page = await openPage(200, 100, { webgl });
      const bar = page.locator('.region-bar');

      await page.evaluate(() => terminalPage.setTerminalSize({ width: 300, height: 140 }));
      await page.evaluate(
        (source) => terminalPage.drawOutput(source),
        LARGE_SCENE_COMMANDS.replace('24,0,3,4,', '24,0,134,44,')
      );
      expect(await readTerminalPixel(page, 90, 10)).toEqual([255, 0, 0, 255]);
      expect(await readTerminalPixel(page, 108, 10)).toEqual([0, 255, 0, 255]);
      expect(await readTerminalPixel(page, 120, 10)).toEqual([4, 8, 26, 255]);
      expect(await bar.boundingBox()).toEqual({ x: 0, y: 20, width: 200, height: 16 });
    }
  );

  it('should cut a higher terminal at the bottom below a region docked at the bottom', async () => {
    const page = await openPage(200, 100);

    await page.evaluate(() => terminalPage.setTerminalSize({ width: 300, height: 140 }));
    await page.evaluate((source) => terminalPage.drawOutput(source), `${DOCK_AT_BOTTOM}\n${LARGE_SCENE_COMMANDS}`);
    await page.evaluate(() => terminalPage.print('<color=#ffffff>newest</color>'));

    const rows = await readTerminalTextRows(page);

    expect(rows.length).toBeGreaterThan(0);
    expect(rows[0]).toBeLessThan(30);
  });

  it("should place a program's scene at its negative position in a terminal of the canvas's size", async () => {
    const page = await openPage(200, 100);

    await page.evaluate(
      (source) => terminalPage.drawOutput(source),
      LARGE_SCENE_COMMANDS.replace('24,0,3,4,', '24,0,-8,-8,')
    );
    expect(await readTerminalPixel(page, 2, 2)).toEqual([255, 0, 0, 255]);
    expect(await readTerminalPixel(page, 12, 2)).toEqual([0, 255, 0, 255]);
  });

  it.each([true, false])(
    'should fit a scene larger than the canvas into it at its aspect ratio (WebGL: %s)',
    async (webgl) => {
      const page = await openPage(200, 150, { webgl });

      await page.evaluate((source) => terminalPage.drawOutput(source), GAME_SCENE_COMMANDS);
      expect((await page.evaluate(() => terminalPage.getPlacementDescription()))?.scale).toBeCloseTo((15 * 100) / 304);
      expect((await page.evaluate(() => terminalPage.getRegionDescription()))?.height).toBeCloseTo(100);
      expect(await readTerminalPixel(page, 3, 3)).toEqual([255, 0, 0, 255]);
      expect(await readTerminalPixel(page, 8, 3)).toEqual([0, 255, 0, 255]);
      expect(await readTerminalPixel(page, 195, 95)).toEqual([0, 255, 0, 255]);
      expect(await readTerminalPixel(page, 195, 140)).toEqual([4, 8, 26, 255]);
    }
  );

  it.each([true, false])('should center a fitted scene across a wider canvas (WebGL: %s)', async (webgl) => {
    const page = await openPage(400, 150, { webgl });

    await page.evaluate((source) => terminalPage.drawOutput(source), GAME_SCENE_COMMANDS);
    expect(await page.evaluate(() => terminalPage.getPlacementDescription())).toMatchObject({ x: 101, y: 1 });
    expect(await readTerminalPixel(page, 50, 50)).toEqual([4, 8, 26, 255]);
    expect(await readTerminalPixel(page, 103, 3)).toEqual([255, 0, 0, 255]);
    expect(await readTerminalPixel(page, 108, 3)).toEqual([0, 255, 0, 255]);
    expect(await readTerminalPixel(page, 295, 95)).toEqual([0, 255, 0, 255]);
    expect(await readTerminalPixel(page, 350, 50)).toEqual([4, 8, 26, 255]);
  });

  it.each([true, false])(
    "should draw the region bar's background in the canvas under a transparent bar element (WebGL: %s)",
    async (webgl) => {
      const page = await openPage(400, 150, { webgl });
      const bar = page.locator('.region-bar');

      await page.evaluate((source) => terminalPage.drawOutput(source), GAME_SCENE_COMMANDS);
      expect(await bar.evaluate((element) => getComputedStyle(element).backgroundColor)).toBe('rgba(0, 0, 0, 0)');
      expect(await readTerminalPixel(page, 200, 99)).toEqual([0, 255, 0, 255]);
      expect(await readTerminalPixel(page, 200, 101)).toEqual([22, 22, 22, 255]);
      expect(await readTerminalPixel(page, 200, 115)).toEqual([22, 22, 22, 255]);
      expect(await readTerminalPixel(page, 200, 117)).toEqual([4, 8, 26, 255]);
      await page.evaluate(() => terminalPage.expectDraw());
      await bar.getByRole('button', { name: 'Collapse region' }).click();
      await page.evaluate(() => terminalPage.awaitDraw());
      expect(await readTerminalPixel(page, 200, 8)).toEqual([22, 22, 22, 255]);
      expect(await readTerminalPixel(page, 200, 20)).toEqual([4, 8, 26, 255]);
    }
  );

  it.each([true, false])('should fit the scene again when the canvas resizes (WebGL: %s)', async (webgl) => {
    const page = await openPage(200, 150, { webgl });

    await page.evaluate((source) => terminalPage.drawOutput(source), GAME_SCENE_COMMANDS);
    await resizeCanvas(page, 100, 300);
    expect(await page.evaluate(() => terminalPage.getRegionDescription())).toMatchObject({ height: 250 });
    expect(await page.evaluate(() => terminalPage.getPlacementDescription())).toMatchObject({ y: 100 });
    expect(await readTerminalPixel(page, 97, 60)).toEqual([4, 8, 26, 255]);
    expect(await readTerminalPixel(page, 97, 140)).toEqual([0, 255, 0, 255]);
    expect(await readTerminalPixel(page, 97, 200)).toEqual([4, 8, 26, 255]);
    await resizeCanvas(page, 800, 500);
    expect(await page.evaluate(() => terminalPage.getPlacementDescription())).toMatchObject({ x: 3, y: 4, scale: 15 });
    expect(await page.evaluate(() => terminalPage.getRegionDescription())).toMatchObject({ height: 304 });
    expect(await readTerminalPixel(page, 20, 10)).toEqual([0, 255, 0, 255]);
    expect(await readTerminalPixel(page, 700, 100)).toEqual([4, 8, 26, 255]);
  });

  it.each([true, false])(
    'should fit the scene again when the program sizes it for another terminal (WebGL: %s)',
    async (webgl) => {
      const page = await openPage(200, 150, { webgl });

      await page.evaluate((source) => terminalPage.drawOutput(source), GAME_SCENE_COMMANDS);
      await page.evaluate((source) => terminalPage.drawOutput(source), SMALLER_SCENE_AREA);
      expect(await page.evaluate(() => terminalPage.getPlacementDescription())).toMatchObject({ version: 2 });
      expect((await page.evaluate(() => terminalPage.getRegionDescription()))?.height).toBeCloseTo(100);
      expect(await readTerminalPixel(page, 190, 50)).toEqual([0, 255, 0, 255]);
      expect(await readTerminalPixel(page, 198, 50)).toEqual([4, 8, 26, 255]);
    }
  );

  it('should replace the screen with a new one that shows the output of a screen', async () => {
    const page = await openPage(100, 96);

    await page.evaluate(() => terminalPage.print('<color=#ffffff>shown</color>'));

    const initialRows = await readTerminalTextRows(page);

    await page.evaluate(
      (source) => terminalPage.showScreen([source, '<color=#ffffff>shown</color>']),
      LARGE_SCENE_COMMANDS
    );
    expect(await page.locator('.region-bar').count()).toBe(1);
    expect(await readTerminalPixel(page, 6, 8)).toEqual([255, 0, 0, 255]);

    const rows = await readTerminalTextRows(page);

    expect(rows).toHaveLength(initialRows.length);
    expect(rows[0]).toBeGreaterThanOrEqual(36);
    await page.evaluate(() => terminalPage.showScreen([]));
    expect(await page.locator('.region-bar').count()).toBe(0);
    expect(await page.evaluate(() => terminalPage.getPlacementDescription())).toBeUndefined();
    expect(await readTerminalTextRows(page)).toEqual([]);
  });

  it('should mark new frames during collapse and show the latest frame on expand', async () => {
    const page = await openPage(20, 60);

    await page.evaluate((source) => terminalPage.drawOutput(source), SCENE_COMMANDS);

    const bar = page.locator('.region-bar');
    const dot = bar.locator('.region-update-dot');
    const initialShot = await takeTerminalScreenshot(page);

    await bar.getByRole('button', { name: 'Collapse region' }).click();
    expect(await dot.isVisible()).toBe(false);
    await page.evaluate(() => terminalPage.redraw());
    expect(await dot.isVisible()).toBe(false);
    await page.evaluate((source) => terminalPage.drawOutput(source), TINT_AND_SHOW);
    expect(await dot.isVisible()).toBe(true);
    expect(await dot.evaluate((element) => getComputedStyle(element).backgroundColor)).toBe('rgb(255, 0, 0)');
    await expect.poll(() => page.evaluate(() => terminalPage.getPlacementDescription())).toMatchObject({ version: 2 });
    await page.evaluate(() => terminalPage.expectDraw());
    await bar.getByRole('button', { name: 'Expand region' }).click();
    await page.evaluate(() => terminalPage.awaitDraw());
    expect(await dot.isVisible()).toBe(false);
    await expect.poll(() => page.evaluate(() => terminalPage.getPlacementDescription())).toMatchObject({ version: 2 });
    expect(await takeTerminalScreenshot(page)).toBe(initialShot);
  });

  it('should cut long lines by the line limits set', async () => {
    const page = await openPage(800, 400);
    const line = '<color=#ff0000>x</color>'.repeat(250);

    const getVertexBytes = () => page.evaluate(() => terminalPage.getVertexBytes());

    await page.evaluate((text) => terminalPage.print(text), line);

    const defaultVertexBytes = await getVertexBytes();

    await page.evaluate(() => terminalPage.setLineLimits({ textPerLine: 256 }));
    await expect.poll(getVertexBytes).toBeLessThan(defaultVertexBytes);
    await page.evaluate(() => terminalPage.setLineLimits(undefined));
    await expect.poll(getVertexBytes).toBe(defaultVertexBytes);
  });

  it('should scroll up with the wheel', async () => {
    const page = await openPage(400, 100);

    await page.evaluate(() => terminalPage.print(Array.from({ length: 40 }, (_, line) => `line ${line}`).join('\n')));

    const beforeScroll = await takeScreenshot(page);

    await page.mouse.move(200, 50);
    await page.evaluate(() => terminalPage.expectDraw());
    await page.mouse.wheel(0, -120);
    await page.evaluate(() => terminalPage.awaitDraw());
    expect(await takeScreenshot(page)).not.toBe(beforeScroll);
  });
});
