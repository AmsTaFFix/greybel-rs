import { describe, expect, it } from 'vitest';

import { EditorPage } from './support/editor-page.js';

const PROGRAM = ['#import greybel from "greybel:util"', 'print("available " + greybel.init)'].join('\n');

describe('run features', () => {
  it('should enable the terminal extension by default and disable it with the toggle', async () => {
    const editor = await EditorPage.open(PROGRAM);
    const { page } = editor;
    const toggle = page.locator('input.terminal-extension-active');

    expect(await toggle.isChecked()).toBe(true);

    await page.locator('button.run').click();
    await expect.poll(() => editor.getTerminalText()).toContain('available 1');
    await expect.poll(() => page.locator('button.run').isEnabled()).toBe(true);

    await toggle.uncheck();
    await page.locator('button.clear').click();
    await page.locator('button.run').click();
    await expect.poll(() => editor.getTerminalText()).toContain('Press any key to continue');
    await page.keyboard.press('Enter');
    await expect.poll(() => editor.getTerminalText()).toContain('available 0');
    await expect.poll(() => page.locator('button.run').isEnabled()).toBe(true);

    expect(await editor.getTerminalText()).not.toContain('available 1');
  });
});
