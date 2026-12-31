import { describe, expect, it } from 'vitest';

import { EditorPage } from './support/editor-page.js';

describe('the editor', () => {
  it('should highlight the code with the language server and show its problems', async () => {
    const editor = await EditorPage.open('f = function(a)\n  return a + 1\nend function\nprint(f(1)\nif x then');
    const { page } = editor;

    await expect.poll(() => page.locator('.cm-token-keyword').count()).toBeGreaterThan(0);
    expect(await page.locator('.cm-token-parameter').first().textContent()).toBe('a');
    await expect.poll(() => page.locator('.cm-lintRange-error').count()).toBeGreaterThan(0);
  });

  it('should colour types and the keywords of syntax features', async () => {
    const editor = await EditorPage.open('let port: number = 22\nf = function(host: string): map|null\nend function');
    const { page } = editor;
    const types = page.locator('.cm-token-type');

    await expect.poll(() => types.allTextContents()).toEqual(['number', 'string', 'map']);
    expect(await types.first().evaluate((element) => getComputedStyle(element).color)).toBe('rgb(77, 124, 244)');
    expect(await page.locator('.cm-token-keyword').first().textContent()).toBe('let');
  });

  it("should colour the code like Grey Hack's code editor", async () => {
    const editor = await EditorPage.open('f = function(n)\n  return n\nend function\nprint(f((1)), [get_shell, "s"])');
    const { page } = editor;
    const getColor = (text: string, selector: string) =>
      page
        .locator(selector, { hasText: new RegExp(`^${text.replace(/[()[\]]/g, '\\$&')}$`) })
        .first()
        .evaluate((element) => getComputedStyle(element).color);

    await expect
      .poll(() => page.locator('.cm-token-default-library').allTextContents())
      .toEqual(['print', 'get_shell']);
    expect(await getColor('print', '.cm-token-default-library')).toBe('rgb(66, 200, 239)');
    expect(await getColor('f', '.cm-token-function')).toBe('rgb(255, 255, 255)');
    expect(await getColor('function', '.cm-token-keyword')).toBe('rgb(249, 38, 114)');
    expect(await getColor('"s"', '.cm-token-string')).toBe('rgb(218, 219, 105)');
    expect(await getColor('1', '.cm-token-number')).toBe('rgb(68, 170, 68)');
    expect(await getColor('(', '.cm-paren-1')).toBe('rgb(115, 164, 231)');
    expect(await getColor('(', '.cm-paren-3')).toBe('rgb(231, 140, 115)');
    expect(await getColor('[', '.cm-square-1')).toBe('rgb(122, 122, 255)');
  });

  it('should highlight the signature a hover shows', async () => {
    const editor = await EditorPage.open('print(1)');
    const { page } = editor;

    await expect.poll(() => page.locator('.cm-token-function').count()).toBeGreaterThan(0);
    await editor.hoverCode('print');

    const name = page.locator('.cm-lsp-hover-tooltip code.language-greyscript-signature span', { hasText: /^print$/ });

    await name.waitFor();
    expect(await name.evaluate((element) => getComputedStyle(element).color)).toBe('rgb(66, 200, 239)');
    expect(
      await page.locator('.cm-lsp-hover-tooltip code.language-greyscript-signature span', { hasText: /^null$/ }).count()
    ).toBe(1);
  });

  it('should jump to a definition in another project file and in a module Greybel ships', async () => {
    const editor = await EditorPage.open(
      EditorPage.encodeProject('main.src', {
        'main.src': '#include "lib.src"\n#import greybel from "greybel:util"\nprint(double(greybel.init))',
        'lib.src': 'double = function(value)\n  return value * 2\nend function'
      })
    );
    const { page } = editor;
    const jumpTo = async (text: string) => {
      await page.locator('.cm-content').click();
      await editor.hoverCode(text);
      await page.mouse.down();
      await page.mouse.up();
      await page.keyboard.press('F12');
    };

    await expect
      .poll(
        async () => {
          await page.mouse.move(0, 0);
          await editor.hoverCode('init');

          return page
            .locator('.cm-lsp-hover-tooltip')
            .textContent({ timeout: 2_000 })
            .catch(() => '');
        },
        { timeout: 30_000 }
      )
      .toContain('init: function(): number');
    // The hover tooltip covers the code that jumpTo clicks until the pointer moves away.
    await page.mouse.move(0, 0);
    await expect.poll(() => page.locator('.cm-tooltip-hover').count()).toBe(0);

    await jumpTo('double');
    await expect.poll(() => editor.getTabPaths()).toContain('lib.src');
    expect(await page.locator('.tab.active').getAttribute('data-path')).toBe('lib.src');

    await editor.getTab('main.src').click();
    await jumpTo('init');
    await expect.poll(() => page.locator('.tab.active').getAttribute('data-path')).toBe('greybel:util');
    await expect.poll(() => page.locator('.cm-content').textContent()).toContain('export init = ');
    expect(await page.locator('.cm-content').getAttribute('aria-readonly')).toBe('true');
  });

  it('should run a program and show its output', async () => {
    const editor = await EditorPage.open(
      EditorPage.encodeProject('main.src', {
        'main.src': 'print("<b>hello</b> " + params[0])',
        'greybel.json': JSON.stringify({ run: { params: ['world'] } })
      })
    );
    const { page } = editor;

    await page.locator('button.run').click();

    await expect.poll(() => editor.getTerminalText()).toContain('hello</b> world');
    await expect.poll(() => page.locator('button.run').isEnabled()).toBe(true);
  });

  it("should copy the terminal's text without its rich-text tags", async () => {
    const editor = await EditorPage.open(
      'print("<b>bold</b> <color=red>red</color> <noparse><b></noparse>")\nprint("two")'
    );
    const { page } = editor;

    await page.locator('button.run').click();
    await expect.poll(() => editor.getTerminalText()).toContain('two');
    await page.locator('button.copy-terminal').click();

    await expect
      .poll(() => page.evaluate(async () => (await navigator.clipboard.readText()).replaceAll('\r\n', '\n')))
      .toBe('bold red <b>\ntwo\n');
  });

  it('should wait between clearing the screen and printing again', async () => {
    const editor = await EditorPage.open(
      'for i in range(3)\n\twait(0.2)\n\tclear_screen\n\tprint(("#" * (3 - i)) + ("-" * i))\nend for'
    );
    const { page } = editor;

    const startTime = Date.now();

    await page.locator('button.run').click();
    await expect.poll(() => page.locator('button.run').isEnabled()).toBe(true);

    expect(Date.now() - startTime).toBeGreaterThanOrEqual(800);
    await expect.poll(async () => (await editor.getTerminalText()).trim()).toBe('###');
  });

  it('should read the input typed on the terminal', async () => {
    const editor = await EditorPage.open('name = user_input("Name: ")\nprint("hi " + name)');
    const { page } = editor;

    await page.locator('button.run').click();
    await expect.poll(() => editor.getTerminalText()).toContain('Name: ');
    await page.keyboard.type('Ada');
    await page.keyboard.press('Enter');

    await expect.poll(() => editor.getTerminalText()).toContain('hi Ada');
  });

  it('should give poll_input the key pressed, and repeat it on every poll while it is down, as the game does', async () => {
    const editor = await EditorPage.open(
      'print("ready")\nkey = ""\nwhile key != "q"\n  key = poll_input\n  if key != "" then print("got " + key)\n  wait(0.3)\nend while'
    );
    const { page } = editor;
    const countOccurrences = async (text: string) => (await editor.getTerminalText()).split(text).length - 1;

    await page.locator('button.run').click();
    await expect.poll(() => editor.getTerminalText()).toContain('ready');
    await page.keyboard.press('w');
    await expect.poll(() => editor.getTerminalText()).toContain('got w');
    await page.keyboard.down('a');
    await expect.poll(() => countOccurrences('got a')).toBeGreaterThanOrEqual(3);
    await page.keyboard.up('a');
    await page.keyboard.press('q');
    await expect.poll(() => editor.getTerminalText()).toContain('got q');

    expect(await countOccurrences('got w')).toBe(1);
  });

  it('should stop at a breakpoint and run code where it stopped', async () => {
    const editor = await EditorPage.open('x = 21\ny = x * 2\nprint(y)');
    const { page } = editor;

    await editor.clickBreakpointGutter(2);
    await page.locator('button.debug').click();
    await editor.waitForStop();

    expect(await page.locator('.cm-stop-line').textContent()).toBe('y = x * 2');
    await page.locator('.debug-evaluate').fill('x + 1');
    await page.locator('.debug-evaluate').press('Enter');
    await expect.poll(() => page.locator('.debug-log').textContent()).toContain('22');
    await page.locator('button.debug-continue').click();

    await expect.poll(() => editor.getTerminalText()).toContain('42');
  });

  it('should profile a run, sort its functions and open a script function', async () => {
    const editor = await EditorPage.open(
      EditorPage.encodeProject('main.src', {
        'main.src': 'import_code("/util.src")\nprint(double(2))',
        'util.src': ['double = function(value)', '  wait(0.01)', '  return value * 2', 'end function'].join('\n')
      })
    );
    const { page } = editor;

    await page.locator('input.profile-active').check();
    await page.locator('button.run').click();
    await page.locator('.profile-report').waitFor();
    await expect.poll(() => page.locator('button.run').isEnabled()).toBe(true);

    const scriptFunction = page.locator('.profile-report tr.script-function[data-function="double"]');
    const nativeFunction = page.locator('.profile-report tr.native-function[data-function="native wait"]');

    await expect.poll(() => scriptFunction.locator('td').first().textContent()).toBe('1');
    await expect.poll(() => nativeFunction.locator('.native-marker').textContent()).toBe('native');
    expect(await nativeFunction.locator('td').nth(3).textContent()).not.toBe('0.0 ms');

    await page.locator('.profile-report thead button', { hasText: 'Function' }).click();
    expect(await page.locator('.profile-report thead th').first().getAttribute('aria-sort')).toBe('ascending');

    const names = await page
      .locator('.profile-report tbody tr')
      .evaluateAll((rows) => rows.map((row) => row.getAttribute('data-function') ?? ''));

    expect(names).toEqual([...names].sort((left, right) => left.localeCompare(right)));
    await scriptFunction.click();
    await expect.poll(() => editor.getShownFile()).toBe('util.src');
    await expect.poll(() => page.locator('.cm-activeLine').textContent()).toBe('  wait(0.01)');
  });

  it('should transform the code', async () => {
    const editor = await EditorPage.open(
      EditorPage.encodeProject('main.src', {
        'main.src': 'value = 1 // a comment\nprint(value)',
        'greybel.json': '{ "build": { "mode": "Uglify" } }'
      })
    );
    const { page } = editor;

    await expect.poll(() => page.locator('.transform-mode').textContent()).toBe('Uglify');
    await page.locator('button.transform').click();

    await expect.poll(() => page.locator('.transform-result').inputValue()).toMatch(/\bprint\([A-Za-z]\)$/);
    expect(await page.locator('.transform-result').inputValue()).not.toMatch(/comment|value/);
  });

  it('should share the code by a link', async () => {
    const editor = await EditorPage.open('print(1)');
    const { page } = editor;

    await page.locator('button.share').click();

    const link = new URL(await page.locator('.link-popup textarea').inputValue());

    expect(decodeURIComponent(atob(link.searchParams.get('c') ?? ''))).toBe('print(1)');
  });

  it('should insert the examples of the API reference into the code', async () => {
    const editor = await EditorPage.open('');
    const { page } = editor;

    await page.locator('button.reference-toggle').click();
    await page.locator('.reference-panel article.member').first().waitFor();

    const shell = page.locator('.reference-panel section.section', {
      has: page.locator('h2', { hasText: /^shell( |$)/ })
    });
    const hostComputer = shell.locator('article.member', {
      has: page.locator('h3 .name', { hasText: /^host_computer$/ })
    });

    await hostComputer.locator('button', { hasText: 'Open in editor' }).click();

    await expect.poll(() => page.locator('.cm-content').textContent()).toContain('host_computer');
  });

  it("should show the Greybel libraries in the reference and insert a module's import", async () => {
    const editor = await EditorPage.open('');
    const { page } = editor;

    await page.locator('button.reference-toggle').click();
    await page.locator('.reference-panel article.member').first().waitFor();

    const tab = page.locator('.reference-panel .tab', { hasText: 'Greybel libraries' });

    if (await tab.isVisible()) {
      await tab.click();
    } else {
      await page.locator('.reference-panel button.menu-toggle').click();
      await page.locator('.reference-panel .tab-choice', { hasText: 'Greybel libraries' }).click();
    }

    const scene = page.locator('.reference-panel section.section', {
      has: page.locator('h2', { hasText: /^greybel:scene$/ })
    });

    await scene.waitFor();
    await scene.locator('.example-box button', { hasText: 'Open in editor' }).first().click();

    await expect.poll(() => page.locator('.cm-content').textContent()).toContain('#import scene from "greybel:scene"');
  });
});
