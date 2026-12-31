import { fileURLToPath } from 'node:url';

import { chromium, type Page } from 'playwright';
import { preview, type PreviewServer } from 'vite';
import { onTestFinished } from 'vitest';

import type { GitHubRelease } from '../../src/releases.js';

const ROOT = fileURLToPath(new URL('../../', import.meta.url));

export const RELEASES: readonly GitHubRelease[] = [
  createRelease('greybel-vs/v3.2.0-draft', true),
  createRelease('greybel-vs/v3.1.0', false, '<h2>Changes</h2><ul><li>A setup page</li></ul>'),
  createRelease('greybel/v0.2.0'),
  createRelease('greybel-vs/v3.0.0'),
  createRelease('greybel-lsp/v0.1.1'),
  createRelease('greyhack-message-hook/v2.0.0')
];

function createRelease(tag: string, draft = false, notes = ''): GitHubRelease {
  return {
    tag_name: tag,
    html_url: `https://github.com/ayecue/greybel-rs/releases/tag/${encodeURIComponent(tag)}`,
    published_at: '2026-11-19T15:42:16Z',
    draft,
    prerelease: false,
    body_html: notes
  };
}

let server: Promise<PreviewServer> | undefined;

function startPreviewServer(): Promise<PreviewServer> {
  server ??= preview({ root: ROOT, mode: 'test', logLevel: 'warn', preview: { port: 0, open: false } });

  return server;
}

export async function openSite(status = 200, releases: readonly GitHubRelease[] = RELEASES): Promise<Page> {
  const url = (await startPreviewServer()).resolvedUrls?.local[0];

  if (url === undefined) throw new Error('the preview server has no address');

  const browser = await chromium.launch();

  onTestFinished(() => browser.close());

  const page = await browser.newPage({ viewport: { width: 1200, height: 900 } });

  page.on('pageerror', (error) => console.error('page error:', error));
  await page.route('https://api.github.com/**', (route) =>
    route.fulfill({
      status,
      contentType: 'application/json',
      headers: { 'Access-Control-Allow-Origin': '*' },
      body: status === 200 ? JSON.stringify(releases) : '{"message":"API rate limit exceeded"}'
    })
  );
  await page.goto(url);
  await page.locator('h1').waitFor();

  return page;
}
