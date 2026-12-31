import { execFileSync, spawn, type ChildProcessByStdio } from 'node:child_process';
import { mkdtempSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import type { Readable, Writable } from 'node:stream';
import { fileURLToPath } from 'node:url';

import { chromium } from 'playwright';
import { beforeAll, describe, expect, inject, it, onTestFinished } from 'vitest';

const APPS = fileURLToPath(new URL('../../../../apps/rs/', import.meta.url));

const LOGIN = `w = create_window("Login", 300, 200)
w.add_input("user", "")
w.add_input("pass", "", 1)
w.add_button("ok", "OK")
w.show
e = w.wait_event
print("event " + e.type + " " + e.id)
print("user " + e.values.user + " pass " + e.values.pass)`;

const OUTPUT_TIMEOUT_MS = 120_000;

type Greybel = ChildProcessByStdio<Writable, Readable, Readable>;

function findAvailablePort(): Promise<number> {
  return new Promise((resolve) => {
    const server = createServer().listen(0, '127.0.0.1', () => {
      const address = server.address();

      server.close(() => resolve(typeof address === 'object' && address !== null ? address.port : 0));
    });
  });
}

async function startGreybel(): Promise<Greybel> {
  const folder = mkdtempSync(join(tmpdir(), 'greybel-window-page-'));

  writeFileSync(join(folder, 'main.src'), LOGIN);

  const child = spawn(join(inject('target'), 'debug', 'greybel'), ['execute', 'main.src', '--gui', 'browser'], {
    cwd: folder,
    stdio: ['pipe', 'pipe', 'pipe'],
    env: {
      ...process.env,
      GREYBEL_NO_BROWSER: '1',
      GREYBEL_OWN_WORLD: 'true',
      GREYBEL_TEST_RELEASE_FEED: 'http://127.0.0.1:9',
      GREYBEL_DAEMON_IDLE_TIMEOUT: '5',
      GREYBEL_DAEMON_PORT: String(await findAvailablePort()),
      GREYBEL_DAEMON_FOLDER: join(folder, 'daemon'),
      GREYBEL_TOOLCHAINS: join(folder, 'toolchains'),
      GREYBEL_WORLDS: join(folder, 'worlds')
    }
  });

  onTestFinished(() => void child.kill());

  return child;
}

function observeOutput(stream: Readable): {
  getText: () => string;
  waitFor: (pattern: RegExp) => Promise<RegExpMatchArray>;
} {
  let text = '';
  const waiters: (() => void)[] = [];

  stream.setEncoding('utf8');
  stream.on('data', (chunk: string) => {
    text += chunk;
    for (const waiter of waiters.splice(0)) waiter();
  });

  return {
    getText: () => text,
    waitFor: async (pattern) => {
      const deadline = Date.now() + OUTPUT_TIMEOUT_MS;

      for (;;) {
        const match = text.match(pattern);

        if (match !== null) return match;
        if (Date.now() > deadline) throw new Error(`no ${String(pattern)} in ${JSON.stringify(text)}`);
        await new Promise<void>((resolve) => {
          waiters.push(resolve);
          setTimeout(resolve, 1000);
        });
      }
    }
  };
}

beforeAll(() => {
  execFileSync(
    'cargo',
    [
      'build',
      '--quiet',
      '--package',
      'greybel-cli',
      '--package',
      'greybel-daemon',
      '--package',
      'greybel-runtime-stdio',
      '--package',
      'greybel-builder-stdio',
      '--package',
      'greybel-doctor-stdio',
      '--package',
      'greybel-lsp-stdio',
      '--package',
      'greyhack-world-server',
      '--package',
      'greyhack-game-watch-stdio'
    ],
    { cwd: APPS, stdio: 'inherit' }
  );
});

describe('the page greybel execute serves', () => {
  it("should show the program's window and send its events back", async () => {
    const greybel = await startGreybel();
    const stderr = observeOutput(greybel.stderr);
    const stdout = observeOutput(greybel.stdout);
    const [, url] = await stderr.waitFor(/Window "Login": (\S+)/);
    const browser = await chromium.launch();

    onTestFinished(() => browser.close());

    const page = await browser.newPage({ viewport: { width: 800, height: 600 }, deviceScaleFactor: 1 });

    await page.goto(url!);
    await expect.poll(() => page.evaluate(() => window.windowPage.getDisplayList() !== undefined)).toBe(true);
    // The window's first frame links the focus order that Tab follows.
    await page.evaluate(() => new Promise(requestAnimationFrame));

    await page.keyboard.press('Tab');
    await page.keyboard.type('web');

    const canvas = (await page.locator('canvas').boundingBox())!;
    const centre = await page.evaluate(() => {
      const list = window.windowPage.getDisplayList()!;
      const region = [...list.regions].reverse().find(({ part }) => part.kind === 'widget' && part.id === 'ok')!;

      return {
        x: region.rect.x + region.rect.width / 2 - list.bounds.x,
        y: region.rect.y + region.rect.height / 2 - list.bounds.y
      };
    });

    await page.mouse.click(canvas.x + centre.x, canvas.y + centre.y);
    await stdout.waitFor(/pass \n/);

    expect(stdout.getText()).toBe('event click ok\nuser web pass \n');
    await expect.poll(() => page.locator('#status').textContent()).toContain('The program ended');
  });
});
