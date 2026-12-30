import { describe, expect, it } from 'vitest';

import { KeyboardInput, KeyMap } from '../src/index.js';
import { Echo } from '../src/io.generated.js';
import { ReadKey, ReadLine } from '../src/io.client.generated.js';
import {
  connect,
  FixtureInputRouter,
  createKeydownEvent,
  keys,
  messages,
  PASSWORD_KEYS,
  createPasswordFixture,
  requestPassword,
  createRenderObserver,
  typeKeys
} from './support/protocol.js';
import { RecordedPage } from './support/recorded-page.js';

describe('the Io protocol', () => {
  it('should show the output batch of the fixture', async () => {
    const { render, shownPromise } = createRenderObserver(['name: ']);
    const program = connect(new RecordedPage(render));

    program.send(messages.output);
    await expect(shownPromise).resolves.toBeUndefined();
  });

  it('should reply to the line input of the fixture', async () => {
    const program = connect(new FixtureInputRouter());
    const line = program.send(messages.readLine);

    await expect(line).resolves.toBe(messages.line);
  });

  it('should reply to the key input of the fixture', async () => {
    const program = connect(new FixtureInputRouter());
    const key = program.send(messages.readKey);

    await expect(key).resolves.toEqual(keys.up);
  });

  it('should read keyboard events as the keys the crate reads', () => {
    const events = [
      { key: 'ArrowUp', code: 'ArrowUp' },
      { key: 'PageDown', code: 'PageDown' },
      { key: 'F5', code: 'F5' },
      { key: 'Shift', code: 'ShiftLeft' },
      { key: 'a', code: 'KeyA' }
    ] as KeyboardEvent[];
    const [up, pageDown, f5, leftShift, char] = events.map((event) => KeyMap.findKey(event));

    expect(up).toEqual(keys.up);
    expect(pageDown).toEqual(keys.pageDown);
    expect(f5).toEqual(keys.f5);
    expect(leftShift).toEqual(keys.leftShift);
    expect(char).toEqual(keys.char);
  });
});

describe('the page routers', () => {
  it('should show the prompt of a line to read', async () => {
    const { keyboard, program, promptRender } = createPasswordFixture();
    const line = program.send(new ReadLine({ prompt: 'password: ', echo: Echo.Masked }));

    await expect(promptRender.shownPromise).resolves.toBeUndefined();
    typeKeys(keyboard, PASSWORD_KEYS);
    await line;
  });

  it('should read the line from the keyboard', async () => {
    const { keyboard, line } = await requestPassword();

    typeKeys(keyboard, PASSWORD_KEYS);
    await expect(line).resolves.toBe('hi');
  });

  it('should show the line masked', async () => {
    const { keyboard, line, maskedRender } = await requestPassword();

    typeKeys(keyboard, PASSWORD_KEYS);
    await expect(maskedRender.shownPromise).resolves.toBeUndefined();
    await line;
  });

  it('should read the next key and prevent the page from handling it', async () => {
    const keyboard = new EventTarget();
    const promptRender = createRenderObserver(['> ']);
    const program = connect(new RecordedPage(promptRender.render), new KeyboardInput(keyboard));
    const key = program.send(new ReadKey({ prompt: '> ' }));

    await promptRender.shownPromise;

    const event = createKeydownEvent('ArrowUp');

    keyboard.dispatchEvent(event);
    await expect(key).resolves.toEqual(keys.up);
    expect(event.defaultPrevented).toBe(true);
  });
});
