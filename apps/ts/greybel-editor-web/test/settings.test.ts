import { describe, expect, it } from 'vitest';

import { EditorPage } from './support/editor-page.js';

describe("the project's greybel.json", () => {
  it('should be listed with its template until its first edit creates it', async () => {
    const editor = await EditorPage.open('print(1)');
    const { page } = editor;
    const entry = editor.getFileEntry('greybel.json');

    expect(await entry.getAttribute('class')).toContain('template');
    await editor.openFile('greybel.json');
    expect(await editor.getShownFile()).toBe('greybel.json');
    expect(await page.locator('.cm-content').textContent()).toContain('"entries": [    "main.src"  ]');
    await editor.typeCode('{ "build": { "mode": "Beautify" } }');

    await expect.poll(() => entry.getAttribute('class')).not.toContain('template');
    await expect.poll(() => page.locator('.transform-mode').textContent()).toBe('Beautify');
  });

  it("should show the language server's problem with it on its line and retain the last valid settings", async () => {
    const editor = await EditorPage.open(
      EditorPage.encodeProject('main.src', {
        'main.src': 'print(1)',
        'greybel.json': '{ "build": { "mode": "Default" } }'
      })
    );
    const { page } = editor;

    await expect.poll(() => page.locator('.transform-mode').textContent()).toBe('Default');
    await editor.openFile('greybel.json');
    await editor.typeCode('{\n  "build": { "mode": "Default" },\n  "unknown": 1\n}');

    await expect.poll(() => page.locator('.cm-lintRange-error').count()).toBe(1);
    expect(await page.locator('.cm-lintRange-error').textContent()).toBe('"unknown": 1');
    expect(await page.locator('.transform-mode').textContent()).toBe('Default');
  });

  it('should give the language server its strictMode', async () => {
    const editor = await EditorPage.open(EditorPage.encodeProject('main.src', { 'main.src': 'x = 1\nx += 1' }));
    const { page } = editor;

    await expect.poll(() => page.locator('.cm-token-variable').count()).toBeGreaterThan(0);
    expect(await page.locator('.cm-lintRange-error').count()).toBe(0);
    await editor.openFile('greybel.json');
    await editor.typeCode('{ "strictMode": true }');
    await editor.openFile('main.src');

    await expect.poll(() => page.locator('.cm-lintRange-error').count()).toBeGreaterThan(0);
  });

  it('should use and update a nested project manifest', async () => {
    const editor = await EditorPage.open(
      EditorPage.encodeProject('tools/main.src', {
        'greybel.json': '{}',
        'main.src': 'x = 1\nx += 1',
        'tools/greybel.json': '{ "strictMode": true }',
        'tools/main.src': 'x = 1\nx += 1'
      })
    );
    const { page } = editor;

    await expect.poll(() => page.locator('.cm-lintRange-error').count()).toBeGreaterThan(0);
    await editor.openFile('main.src');
    await expect.poll(() => page.locator('.cm-token-variable').count()).toBeGreaterThan(0);
    expect(await page.locator('.cm-lintRange-error').count()).toBe(0);

    await editor.openFile('tools/greybel.json');
    await editor.typeCode('{ "strictMode": false }');
    await editor.openFile('tools/main.src');

    await expect.poll(() => page.locator('.cm-lintRange-error').count()).toBe(0);
  });

  it('should complete and describe its settings', async () => {
    const editor = await EditorPage.open('print(1)');
    const { page } = editor;

    await editor.openFile('greybel.json');
    await editor.typeCode('{ "run": { "');
    await page.keyboard.press('Control+Space');
    await page.locator('.cm-tooltip-autocomplete').waitFor();
    expect(await page.locator('.cm-tooltip-autocomplete').textContent()).toContain('seed');

    await page.keyboard.press('Escape');
    await editor.typeCode('{ "run": { "seed": "x" } }');
    await editor.hoverCode('"seed"');

    await expect.poll(() => page.locator('.cm-manifest-hover').textContent()).toContain('Seed text');
    expect(await page.locator('.cm-manifest-hover').textContent()).toContain('Default: "test"');
  });
});

describe('the world', () => {
  it('should be generated from run.seed, and again by New world', async () => {
    const editor = await EditorPage.open(
      EditorPage.encodeProject('main.src', {
        'main.src': [
          'computer = get_shell.host_computer',
          'print("router " + get_router("8.8.8.8").essid_name + " " + (computer.File(home_dir + "/mark.txt") != null))',
          'computer.touch(home_dir, "mark.txt")'
        ].join('\n'),
        'greybel.json': JSON.stringify({ run: { seed: 'other' } })
      })
    );
    const { page } = editor;
    const run = async (count: number): Promise<string> => {
      await page.locator('button.run').click();
      await expect.poll(async () => (await editor.getTerminalText()).match(/router \S+ \d/g)?.length ?? 0).toBe(count);

      return (await editor.getTerminalText()).match(/router \S+ \d/g)!.at(-1)!;
    };

    const firstRun = await run(1);
    const secondRun = await run(2);

    await page.locator('button.reset-world').click();

    const resetRun = await run(3);

    await editor.openFile('greybel.json');
    await editor.typeCode(JSON.stringify({ run: { seed: 'third' } }));
    await page.locator('button.reset-world').click();

    const newSeedRun = await run(4);

    expect([secondRun, resetRun]).toEqual([firstRun.replace(/0$/, '1'), firstRun]);
    expect(newSeedRun.split(' ')[1]).not.toBe(firstRun.split(' ')[1]);
  });
});

describe('the terminals', () => {
  it('should each run their own script', async () => {
    const editor = await EditorPage.open(
      EditorPage.encodeProject('a.src', { 'a.src': 'print("ran a")', 'b.src': 'print("ran b")' })
    );
    const { page } = editor;

    await page.locator('button.run').click();
    await expect.poll(() => editor.getTerminalText()).toContain('ran a');
    await page.locator('button.terminal-add').click();
    await page.locator('select.script').selectOption('b.src');
    await page.locator('button.run').click();

    await expect.poll(() => editor.getTerminalText()).toContain('ran b');
    expect(await editor.getTerminalText()).not.toContain('ran a');
    expect(await page.locator('.terminal-tab.active .terminal-script').textContent()).toBe('b.src');
  });

  it('should split long lines by run.lineLimits', async () => {
    const script = [
      'line = ""',
      'for i in range(1, 250)',
      '  line = line + "<color=#ff0000>x</color>"',
      'end for',
      'print(line)',
      'print("done")'
    ].join('\n');
    const countLines = async (manifest: object) => {
      const editor = await EditorPage.open(
        EditorPage.encodeProject('main.src', { 'main.src': script, 'greybel.json': JSON.stringify(manifest) })
      );
      const { page } = editor;

      await page.locator('button.run').click();
      await expect.poll(() => editor.getTerminalText()).toContain('done');
      await page.locator('button.copy-terminal').click();

      const readClipboard = () => page.evaluate(() => navigator.clipboard.readText());

      await expect.poll(readClipboard).toContain('done');

      const text = (await readClipboard()).replaceAll('\r\n', '\n');

      return text.split('\n').filter((line) => line !== '' && line !== 'done').length;
    };

    expect(await countLines({})).toBe(34);
    expect(await countLines({ run: { lineLimits: { textPerLine: 256 } } })).toBe(1);
  });

  it('should follow the renaming of their script', async () => {
    const editor = await EditorPage.open(
      EditorPage.encodeProject('a.src', { 'a.src': 'print("ran a")', 'b.src': 'print(1)' })
    );
    const { page } = editor;

    await page.locator('select.script').selectOption('a.src');
    await editor.getFileEntry('a.src').locator('.file-path').dblclick();
    await page.locator('input.file-name').fill('c.src');
    await page.locator('input.file-name').press('Enter');

    await expect.poll(() => page.locator('.terminal-tab.active .terminal-script').textContent()).toBe('c.src');
    await page.locator('button.run').click();
    await expect.poll(() => editor.getTerminalText()).toContain('ran a');
  });
});
