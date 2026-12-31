import { expect, it } from 'vitest';

import { openSite } from './support/browser.js';

it('should link to the web editor, the API reference and the guide', async () => {
  const page = await openSite();
  const resources = page.locator('a.resource');

  expect(await page.title()).toBe('GreyScript – Tools for Grey Hack Scripting');
  expect(await page.locator('meta[name="description"]').getAttribute('content')).toContain('Grey Hack');
  expect(await page.locator('link[rel="canonical"]').getAttribute('href')).toBe('https://main.greyscript.org/');
  expect(await resources.evaluateAll((links) => links.map((link) => (link as HTMLAnchorElement).href))).toEqual([
    'https://editor.greyscript.org/',
    'https://documentation.greyscript.org/',
    'https://documentation.greyscript.org/?tab=guide'
  ]);
});

it('should show the newest release of each program, without drafts', async () => {
  const page = await openSite();
  const extension = page.locator('article[aria-label="VS Code extension"]');

  await expect.poll(() => extension.locator('.version').textContent()).toBe('3.1.0');
  expect(await extension.locator('.version').getAttribute('href')).toBe(
    'https://github.com/ayecue/greybel-rs/releases/tag/greybel-vs%2Fv3.1.0'
  );
  expect(await extension.locator('.links a').allTextContents()).toEqual([
    'Marketplace',
    'Open VSX',
    'Release and downloads'
  ]);
  expect(await page.locator('article[aria-label="Greybel command line"] .version').textContent()).toBe('0.2.0');
  expect(await page.locator('article[aria-label="Message hook"] .version').textContent()).toBe('2.0.0');
  expect(await page.locator('article[aria-label="Setup wizard"] .version').count()).toBe(0);

  await extension.locator('summary').click();

  expect(await extension.locator('.notes li').textContent()).toBe('A setup page');
});

it('should link to the releases on GitHub when GitHub refuses the list', async () => {
  const page = await openSite(403);
  const note = page.locator('p.note', { hasText: "couldn't be read" });

  await note.waitFor();

  expect(await note.textContent()).toContain('HTTP 403');
  expect(await note.locator('a').getAttribute('href')).toBe('https://github.com/ayecue/greybel-rs/releases');
  expect(await page.locator('article.product').count()).toBe(5);
});
