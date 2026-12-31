import { readFile } from 'node:fs/promises';

import { strFromU8, unzipSync } from 'fflate';
import type { Page } from 'playwright';
import { describe, expect, it } from 'vitest';

import { EditorPage } from './support/editor-page.js';
import { GREET_SCRIPT } from './support/project.js';

const MANIFEST = JSON.stringify({ entries: ['main.src'], build: { mode: 'Default' } });

async function downloadZip(page: Page, selector: string): Promise<Record<string, string>> {
  const [download] = await Promise.all([page.waitForEvent('download'), page.locator(selector).click()]);
  const files = unzipSync(await readFile(await download.path()));

  return Object.fromEntries(Object.entries(files).map(([path, bytes]) => [path, strFromU8(bytes)]));
}

async function useOriginFolder(page: Page): Promise<void> {
  await page.addInitScript(() => {
    Object.assign(window, {
      showDirectoryPicker: async () =>
        (await navigator.storage.getDirectory()).getDirectoryHandle('project', { create: true })
    });
  });
}

function writeOriginFiles(page: Page, files: Readonly<Record<string, string>>): Promise<void> {
  return page.evaluate(async (entries) => {
    const project = await (await navigator.storage.getDirectory()).getDirectoryHandle('project', { create: true });

    for (const [path, code] of Object.entries(entries)) {
      const segments = path.split('/');
      let folder = project;

      for (const segment of segments.slice(0, -1)) folder = await folder.getDirectoryHandle(segment, { create: true });

      const writableStream = await (await folder.getFileHandle(segments.at(-1)!, { create: true })).createWritable();

      await writableStream.write(code);
      await writableStream.close();
    }
  }, files);
}

function readOriginFile(page: Page, path: string): Promise<string> {
  return page.evaluate(async (target) => {
    let folder = await (await navigator.storage.getDirectory()).getDirectoryHandle('project');
    const segments = target.split('/');

    for (const segment of segments.slice(0, -1)) folder = await folder.getDirectoryHandle(segment);

    return (await (await folder.getFileHandle(segments.at(-1)!)).getFile()).text();
  }, path);
}

describe('project files', () => {
  it('should build the entries of greybel.json with their imports and download the build', async () => {
    const editor = await EditorPage.open(
      EditorPage.encodeProject('main.src', {
        'main.src': 'import_code("/lib/util.src")\nprint(greet("Ada"))',
        'lib/util.src': GREET_SCRIPT,
        'greybel.json': MANIFEST
      })
    );
    const { page } = editor;

    await page.locator('button.build').click();

    await expect.poll(() => page.locator('select.build-file option').allTextContents()).toContain('main.src');
    expect(await page.locator('.transform-result').inputValue()).toContain('greet("Ada")');

    const files = await downloadZip(page, 'button.download-build');

    expect(Object.keys(files)).toContain('main.src');
    expect(Object.values(files).join('\n')).toContain('greet');
  });

  it('should report a build error with its file', async () => {
    const editor = await EditorPage.open(
      EditorPage.encodeProject('main.src', {
        'main.src': 'import_code("/lib/util.src")',
        'lib/util.src': 'print(',
        'greybel.json': MANIFEST
      })
    );
    const { page } = editor;

    await page.locator('button.build').click();

    await expect
      .poll(() => page.locator('.notices li').allTextContents())
      .toEqual([expect.stringMatching(/^Build error in lib\/util\.src: /)]);
  });

  it('should download the project as a ZIP file', async () => {
    const editor = await EditorPage.open(
      EditorPage.encodeProject('main.src', { 'main.src': 'print(1)', 'lib/util.src': GREET_SCRIPT })
    );

    expect(await downloadZip(editor.page, 'button.download-project')).toEqual({
      'main.src': 'print(1)',
      'lib/util.src': GREET_SCRIPT
    });
  });

  it('should open a local folder, save to it, reload its changes and reopen it after a reload', async () => {
    const editor = await EditorPage.open('print(0)', useOriginFolder);
    const { page } = editor;

    await writeOriginFiles(page, {
      'main.src': 'import_code("/lib/util.src")',
      'lib/util.src': GREET_SCRIPT,
      'greybel.json': MANIFEST,
      'readme.md': '# skipped',
      'node_modules/skipped.src': 'print(1)',
      '.git/skipped.src': 'print(1)'
    });
    await page.locator('button.open-folder').click();

    await expect
      .poll(() => page.locator('.file-list li.file').evaluateAll((items) => items.map((item) => item.dataset.path)))
      .toEqual(['lib/util.src', 'main.src']);
    expect(await page.locator('.file-list li.manifest.template').count()).toBe(0);

    await editor.openFile('main.src');
    await editor.typeCode('print("saved")');
    await page.locator('button.save-to-disk').click();

    await expect.poll(() => readOriginFile(page, 'main.src')).toBe('print("saved")');

    await writeOriginFiles(page, { 'lib/util.src': 'changed = 1', 'new.src': 'print("new")' });
    await page.evaluate(() => window.dispatchEvent(new Event('focus')));

    await expect.poll(() => editor.getFileEntry('new.src').count()).toBe(1);
    await editor.openFile('lib/util.src');
    await expect.poll(() => page.locator('.cm-content').textContent()).toBe('changed = 1');

    const url = new URL(page.url());

    url.search = '';
    await page.goto(url.toString());
    await page.locator('.cm-content').waitFor();

    await expect.poll(() => page.locator('button.save-to-disk').count()).toBe(1);
    expect(await editor.getFileEntry('new.src').count()).toBe(1);

    await page.locator('button.clear-workspace').click();
    await expect.poll(() => page.locator('.cm-content').textContent()).toBe('print("Hello world")');
    expect(await page.locator('button.save-to-disk').count()).toBe(0);
    expect(await readOriginFile(page, 'main.src')).toBe('print("saved")');

    await page.reload();
    await page.locator('.cm-content').waitFor();
    expect(await page.locator('button.save-to-disk').count()).toBe(0);
    expect(await page.locator('.cm-content').textContent()).toBe('print("Hello world")');
  });
});
