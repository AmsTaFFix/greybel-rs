import { describe, expect, it } from 'vitest';

import { EditorPage } from './support/editor-page.js';

describe('the workspace', () => {
  it('should clear the project, breakpoints, watches and share parameters after confirmation', async () => {
    const project = EditorPage.encodeProject('main.src', {
      'main.src': 'print("custom")',
      'other.src': 'print("other")'
    });
    const editor = await EditorPage.openWithQuery(
      new URLSearchParams({ c: btoa(encodeURIComponent(project)), layout: 'compact' }),
      async (page) => {
        await page.addInitScript(() => {
          localStorage.setItem('greybel-editor-project', 'print("old")');
          localStorage.setItem('greybel-editor-watches', JSON.stringify(['oldValue']));
        });
      }
    );
    const { page } = editor;

    await editor.clickBreakpointGutter(1);
    await page.locator('button.share').click();
    page.removeAllListeners('dialog');
    page.once('dialog', (dialog) => void dialog.dismiss());
    await page.locator('button.clear-workspace').click();

    expect(await page.locator('.cm-content').textContent()).toBe('print("custom")');
    expect(await editor.getFileEntry('other.src').count()).toBe(1);
    expect(await page.locator('.link-popup').count()).toBe(1);

    let confirmation = '';

    page.once('dialog', (dialog) => {
      confirmation = dialog.message();
      void dialog.accept();
    });
    await page.locator('button.clear-workspace').click();

    await expect.poll(() => page.locator('.cm-content').textContent()).toBe('print("Hello world")');
    expect(confirmation).toContain('Files on disk are not changed.');
    expect(await editor.getFileEntry('other.src').count()).toBe(0);
    expect(await page.locator('.cm-breakpoint:visible').count()).toBe(0);
    expect(await page.locator('.link-popup').count()).toBe(0);
    expect(await page.evaluate(() => localStorage.getItem('greybel-editor-project'))).toBeNull();
    expect(await page.evaluate(() => localStorage.getItem('greybel-editor-watches'))).toBeNull();

    const url = new URL(page.url());

    expect(url.searchParams.has('c')).toBe(false);
    expect(url.searchParams.has('id')).toBe(false);
    expect(url.searchParams.get('layout')).toBe('compact');
  });
});
