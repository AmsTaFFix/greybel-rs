import { describe, expect, it } from 'vitest';

import { ScriptWindowPage } from './support/script-window.js';

const LOGIN = [
  'w = create_window("Login", 300, 200)',
  'w.add_input("user")',
  'w.add_button("ok", "OK")',
  'w.show',
  'e = w.wait_event',
  'print(e.type + " " + e.id + " " + e.values.user)',
  'e = w.wait_event',
  'print("got " + e.type)',
  'user_input("end")'
].join('\n');

const PROGRESS = [
  'window = create_window("progress", 320, 240)',
  'window.add_progress("empty", 0)',
  'window.add_progress("half", 0.5)',
  'window.add_progress("full", 1)',
  'bar = window.add_progress("bar", 0.75)',
  'bar.set_color("#3366FF")',
  'window.show',
  'while true',
  '\twindow.wait_event',
  'end while'
].join('\n');

describe('script windows', () => {
  it("should show a program's window and send it the typed text with a button click", async () => {
    const windows = await ScriptWindowPage.open(LOGIN);
    const { editor, page } = windows;

    await windows.run();
    expect(await windows.frames.getAttribute('aria-label')).toBe('Login');

    await windows.click('widget', 'user');
    await expect
      .poll(() => page.locator('.script-window-frame input').evaluate((field) => field === document.activeElement))
      .toBe(true);
    await page.keyboard.type('bob');
    await windows.click('widget', 'ok');

    await expect.poll(() => editor.getTerminalText()).toContain('click ok bob');
  });

  it('should send close from the title bar and hide the window', async () => {
    const windows = await ScriptWindowPage.open(LOGIN);
    const { editor } = windows;

    await windows.run();
    await windows.click('widget', 'ok');
    await expect.poll(() => editor.getTerminalText()).toContain('click ok');
    await windows.click('close');

    await expect.poll(() => editor.getTerminalText()).toContain('got close');
    expect(await windows.canvas.isVisible()).toBe(false);
  });

  it("should hide the window on the program's close and remove it when the run ends", async () => {
    const windows = await ScriptWindowPage.open(
      'w = create_window("T")\nw.add_label("l", "x")\nw.show\nuser_input("shown")\nw.close\nuser_input("closed")'
    );
    const { editor, page } = windows;

    await windows.run();
    await expect.poll(() => editor.getTerminalText()).toContain('shown');
    await page.locator('canvas.terminal').press('Enter');
    await expect.poll(() => editor.getTerminalText()).toContain('closed');
    await expect.poll(() => windows.canvas.isVisible()).toBe(false);
    expect(await windows.frames.count()).toBe(1);

    await page.locator('canvas.terminal').press('Enter');

    await expect.poll(() => page.locator('button.run').isEnabled()).toBe(true);
    expect(await windows.frames.count()).toBe(0);
  });

  it('should remove the window of a stopped run', async () => {
    const windows = await ScriptWindowPage.open('w = create_window("T")\nw.add_button("b")\nw.show\nw.wait_event');
    const { page } = windows;

    await windows.run();
    await page.locator('button.stop').click();

    await expect.poll(() => page.locator('button.run').isEnabled()).toBe(true);
    expect(await windows.frames.count()).toBe(0);
  });

  it('should stop a program that waits on its closed window in a loop, then run it again', async () => {
    const windows = await ScriptWindowPage.open(PROGRESS);
    const { page } = windows;
    const run = page.locator('button.run');

    await windows.run();
    await windows.click('close');
    await expect.poll(() => windows.canvas.isVisible()).toBe(false);
    await page.locator('button.stop').click();
    await expect.poll(() => run.isEnabled(), { timeout: 5000 }).toBe(true);

    await windows.run();
    await page.locator('button.stop').click();
    await expect.poll(() => run.isEnabled(), { timeout: 5000 }).toBe(true);
    expect(await windows.frames.count()).toBe(0);
  });

  it('should move the window by its title bar', async () => {
    const windows = await ScriptWindowPage.open(LOGIN);
    const { page } = windows;

    await windows.run();

    const before = await windows.canvas.boundingBox();
    const title = await windows.findCentre('title');

    await page.mouse.move(title.x, title.y);
    await page.mouse.down();
    await page.mouse.move(title.x - 100, title.y - 50, { steps: 4 });
    await page.mouse.up();

    const after = await windows.canvas.boundingBox();

    expect(after?.x).toBeCloseTo((before?.x ?? 0) - 100, 0);
    expect(after?.y).toBeCloseTo((before?.y ?? 0) - 50, 0);
  });
});
