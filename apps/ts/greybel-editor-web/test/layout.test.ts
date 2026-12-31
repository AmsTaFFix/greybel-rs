import type { Locator } from 'playwright';
import { describe, expect, it } from 'vitest';

import { EditorPage } from './support/editor-page.js';

async function getWidth(locator: Locator): Promise<number> {
  return (await locator.boundingBox())?.width ?? 0;
}

async function getHeight(locator: Locator): Promise<number> {
  return (await locator.boundingBox())?.height ?? 0;
}

describe('the parts of the page', () => {
  it('should be resized by dragging a splitter, for the next visit too, until a double click resets it', async () => {
    const editor = await EditorPage.open('print(1)');
    const { page } = editor;
    const files = page.locator('.file-list');

    expect(await getWidth(files)).toBe(200);
    await editor.dragSplitter('file-list', 100, 0);
    expect(await getWidth(files)).toBe(300);

    await page.reload();
    await page.locator('.cm-content').waitFor();
    expect(await getWidth(files)).toBe(300);

    await editor.getSplitter('file-list').dblclick();
    expect(await getWidth(files)).toBe(200);
  });

  it('should retain both neighbours of a splitter at their least size', async () => {
    const editor = await EditorPage.open('print(1)');
    const { page } = editor;

    await editor.dragSplitter('file-list', -500, 0);

    expect(await getWidth(page.locator('.file-list'))).toBe(120);
  });

  it('should show a link to star the repository in the toolbar', async () => {
    const editor = await EditorPage.open('print(1)');
    const link = editor.page.locator('.toolbar a.star-link');

    expect(await link.textContent()).toBe('');
    expect(await link.getAttribute('aria-label')).toBe('Star on GitHub');
    expect(await link.locator('.codicon-star-full').count()).toBe(1);
    expect(await link.getAttribute('href')).toBe('https://github.com/ayecue/greybel-rs');
    expect(await link.getAttribute('target')).toBe('_blank');
  });

  it('should show the Greybel logo in the toolbar and as the icon of the page', async () => {
    const editor = await EditorPage.open('print(1)');
    const { page } = editor;

    expect(await page.locator('.toolbar h1').textContent()).toBe('Greybel Editor');
    expect(await page.locator('.page-summary').count()).toBe(0);
    expect(await page.locator('meta[name="description"]').getAttribute('content')).toContain('GreyScript');
    expect(await page.locator('.toolbar h1 img.logo').getAttribute('src')).toBe(
      'https://greybel-assets.fra1.digitaloceanspaces.com/brand/greybel-logo.png'
    );
    expect(await page.locator('link[rel="icon"]').getAttribute('href')).toBe(
      'https://greybel-assets.fra1.digitaloceanspaces.com/brand/favicon.ico'
    );
  });

  it('should show icon actions in one toolbar row without overflow at 375 px', async () => {
    const editor = await EditorPage.open('print(1)');
    const { page } = editor;
    const actions = page.locator('.toolbar > button, .toolbar > a.star-link');

    for (const action of await actions.all()) {
      expect(await action.textContent()).toBe('');
      expect(await action.getAttribute('title')).toBe(await action.getAttribute('aria-label'));
      expect(await action.locator('.codicon').count()).toBe(1);
    }

    await page.setViewportSize({ width: 375, height: 800 });

    const sizes = await page.locator('.toolbar').evaluate((toolbar) => {
      const bounds = toolbar.getBoundingClientRect();
      const children = Array.from(toolbar.children)
        .filter((child) => getComputedStyle(child).display !== 'none')
        .map((child) => {
          const rect = child.getBoundingClientRect();

          return { center: rect.top + rect.height / 2, left: rect.left, right: rect.right };
        });

      return {
        top: bounds.top,
        left: bounds.left,
        right: bounds.right,
        width: toolbar.clientWidth,
        scrollWidth: toolbar.scrollWidth,
        children
      };
    });

    expect(sizes.scrollWidth).toBeLessThanOrEqual(sizes.width);
    expect(new Set(sizes.children.map((child) => child.center)).size).toBe(1);
    for (const child of sizes.children) {
      expect(child.left).toBeGreaterThanOrEqual(sizes.left);
      expect(child.right).toBeLessThanOrEqual(sizes.right);
    }

    expect(await page.locator('.toolbar .hint').isVisible()).toBe(false);
    expect(await page.locator('.toolbar .title-text').isVisible()).toBe(false);
  });

  it("should fit the page's width with the API reference open", async () => {
    const editor = await EditorPage.open('print(1)');
    const { page } = editor;

    await page.locator('button.reference-toggle').click();
    await page.locator('.reference-panel').waitFor();

    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(1400);
    expect(await editor.getSplitter('reference').isVisible()).toBe(true);
  });

  it("should fit the API reference's menu into its panel", async () => {
    const editor = await EditorPage.open('print(1)');
    const { page } = editor;

    await page.setViewportSize({ width: 1400, height: 500 });
    await page.locator('button.reference-toggle').click();
    await page.locator('.reference-panel button.menu-toggle').click();

    const menu = await page.locator('#reference-menu').boundingBox();
    const panel = await page.locator('.reference-panel').boundingBox();

    expect((menu?.y ?? 0) + (menu?.height ?? 0)).toBeLessThanOrEqual((panel?.y ?? 0) + (panel?.height ?? 0));
  });

  it('should be resized with the arrow keys on a splitter', async () => {
    const editor = await EditorPage.open('print(1)');
    const { page } = editor;
    const panels = page.locator('.panels');
    const previousHeight = await getHeight(panels);

    await editor.getSplitter('panels').focus();
    await page.keyboard.press('ArrowUp');

    expect(await getHeight(panels)).toBe(Math.round(previousHeight) + 16);
  });

  it('should resize the transform panel against the execute panel', async () => {
    const editor = await EditorPage.open('print(1)');
    const { page } = editor;
    const transform = page.locator('.transform-panel');
    const previousWidth = await getWidth(transform);

    await editor.dragSplitter('transform', 50, 0);

    expect(await getWidth(transform)).toBe(Math.round(previousWidth + 50));
  });
});
