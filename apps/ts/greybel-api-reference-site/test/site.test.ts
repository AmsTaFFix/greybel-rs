import { expect, it } from 'vitest';

import { openSite } from './support/browser.js';

it('should show the GreyScript reference first', async () => {
  const page = await openSite();

  expect(await page.title()).toBe('GreyScript API Reference – Grey Hack Scripting Documentation');
  expect(await page.locator('.page-summary').count()).toBe(0);
  expect(await page.locator('.overview h1').textContent()).toBe('GreyScript API – Unofficial Documentation');
  expect(await page.locator('.tab[aria-selected="true"]').textContent()).toBe('API reference');
  expect(await page.locator('.overview h1 img.logo').getAttribute('src')).toBe(
    'https://greybel-assets.fra1.digitaloceanspaces.com/brand/greybel-logo.png'
  );
  expect(await page.locator('link[rel="icon"]').getAttribute('href')).toBe(
    'https://greybel-assets.fra1.digitaloceanspaces.com/brand/favicon.ico'
  );
});

it('should retain the selected tab in the address', async () => {
  const page = await openSite();

  await page.locator('.tab', { hasText: 'Guide' }).click();
  await expect.poll(() => new URL(page.url()).searchParams.get('tab')).toBe('guide');
  await page.reload();
  await page.locator('section.chapter').first().waitFor();

  expect(await page.locator('.tab[aria-selected="true"]').textContent()).toBe('Guide');
  expect(await page.title()).toBe('GreyScript Scripting Guide – Grey Hack Scripting Documentation');
  expect(await page.locator('link[rel="canonical"]').getAttribute('href')).toMatch(/\/\?tab=guide$/);
  await expect.poll(() => page.locator('section.chapter:visible').count()).toBe(18);
});

it('should open the Greybel libraries filtered as the address says, and copy the link of a library function', async () => {
  const page = await openSite('?tab=libraries&filter=scene.Image.blit');
  const blit = page.locator('article.member', { has: page.locator('h3 .name', { hasText: /^blit$/ }) });

  expect(await page.locator('.tab[aria-selected="true"]').textContent()).toBe('Greybel libraries');
  expect(await page.title()).toBe('Greybel Libraries – Grey Hack Scripting Documentation');
  expect(await page.locator('input[aria-label="Search the libraries"]').inputValue()).toBe('scene.Image.blit');
  await expect.poll(() => page.locator('#panel-libraries article.member:visible').count()).toBe(1);

  await blit.locator('button.action', { hasText: 'Copy link' }).click();

  const copiedUrl = new URL(await page.evaluate(() => navigator.clipboard.readText()));

  expect([copiedUrl.searchParams.get('tab'), copiedUrl.searchParams.get('filter')]).toEqual([
    'libraries',
    'Image.blit'
  ]);
});

it('should filter the reference as its address says', async () => {
  const page = await openSite('?filter=shell.host');

  expect(await page.locator('input[aria-label="Search the API"]').inputValue()).toBe('shell.host');
  await expect.poll(() => page.locator('article.member:visible').count()).toBe(2);
});

it('should show the part of the guide its address links to, and copy the link of a part', async () => {
  const page = await openSite('?tab=guide#guide-values-lists');
  const lists = page.locator('#guide-values-lists');

  await expect.poll(async () => (await lists.boundingBox())?.y ?? -1).toBeGreaterThanOrEqual(0);
  expect((await lists.boundingBox())!.y).toBeLessThan(200);

  const strings = page.locator('#guide-values-strings');

  await strings.scrollIntoViewIfNeeded();
  await strings.hover();
  await strings.locator('a.heading-link').click();

  const copiedUrl = new URL(await page.evaluate(() => navigator.clipboard.readText()));

  expect([copiedUrl.searchParams.get('tab'), copiedUrl.hash]).toEqual(['guide', '#guide-values-strings']);
});
