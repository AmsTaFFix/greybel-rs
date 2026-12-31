// @vitest-environment jsdom
import { ApplyGuiOps, CensorMode, GuiEvent, GuiEventKind, GuiOp } from 'greybel-io-web';
import { BinaryWriter } from '@typeport/typecast-binary';
import { afterEach, describe, expect, it } from 'vitest';

import { KeyRoute, routeKey } from '../src/index.js';
import { openWindow, pressKey } from './support/controller.js';
import { FakeCore, createDisplayList, createEditor } from './support/fake-core.js';

afterEach(() => document.body.replaceChildren());

describe('the editing overlay', () => {
  it('should place a native input over the edited text, clipped to its viewport', () => {
    const core = new FakeCore();

    core.list = createDisplayList(createEditor());

    const { window } = openWindow(core, 2);
    const field = window.element.querySelector('input')!;
    const clip = field.parentElement!;

    expect([clip.style.left, clip.style.top, clip.style.width, clip.style.height]).toEqual([
      '64px',
      '200px',
      '504px',
      '48px'
    ]);
    expect([field.style.left, field.style.top, field.style.width, field.style.height]).toEqual([
      '4px',
      '4px',
      '496px',
      '40px'
    ]);
    expect([field.value, field.type, field.maxLength, field.style.fontSize]).toEqual(['bob', 'text', 256, '32px']);
    expect([field.selectionStart, field.selectionEnd]).toEqual([0, 3]);
    expect(document.activeElement).toBe(field);
    expect(core.find('set_native_editor')).toEqual([[true]]);
  });

  it('should use a textarea for a text area and a password field for a password', () => {
    const core = new FakeCore();

    core.list = createDisplayList(createEditor({ isMultiline: true }));

    const { window } = openWindow(core);

    expect(window.element.querySelector('textarea')).not.toBeNull();

    core.list = createDisplayList(createEditor({ id: 'pass', isPassword: true }));
    window.applyGame('[]');

    expect(window.element.querySelector('textarea')).toBeNull();
    expect(window.element.querySelector('input')!.type).toBe('password');
  });

  it("should send the field's text to the core and take the program's", () => {
    const core = new FakeCore();

    core.list = createDisplayList(createEditor());

    const { window } = openWindow(core);
    const field = window.element.querySelector('input')!;

    field.value = 'bobby';
    field.dispatchEvent(new Event('input'));
    core.list = createDisplayList(createEditor({ text: 'alice' }));
    window.applyGame('[]');

    expect(core.find('set_input_text')).toEqual([['name', 'bobby']]);
    expect(field.value).toBe('alice');
  });

  it('should remove the field when the edit ends', () => {
    const core = new FakeCore();

    core.list = createDisplayList(createEditor());

    const { window } = openWindow(core);

    core.list = createDisplayList();
    window.applyGame('[]');

    expect(window.element.querySelector('input')).toBeNull();
  });
});

describe('the keys', () => {
  it("should give the window its keys and prevent the page's", () => {
    const { core, window } = openWindow();
    const tab = pressKey(window.element, 'Tab', { shiftKey: true });
    const letter = pressKey(window.element, 'a');

    pressKey(window.element, ' ');
    pressKey(window.element, 'ArrowDown');

    expect([tab.defaultPrevented, letter.defaultPrevented]).toEqual([true, false]);
    expect(core.find('key_down')).toEqual([
      ['Tab', true],
      [' ', false],
      ['ArrowDown', false]
    ]);
  });

  it("should leave a field its keys, but Tab, Escape and a single line's Enter", () => {
    const core = new FakeCore();

    core.list = createDisplayList(createEditor());

    const { window } = openWindow(core);
    const field = window.element.querySelector('input')!;

    for (const key of ['ArrowLeft', 'Home', ' ', 'a', 'Enter', 'Escape', 'Tab']) pressKey(field, key);

    expect(core.find('key_down')).toEqual([
      ['Enter', false],
      ['Escape', false],
      ['Tab', false]
    ]);
  });

  it("should route a text area's Enter, IME keys and shortcuts to the page", () => {
    const area = createEditor({ isMultiline: true });
    const press = { isComposing: false, ctrlKey: false, metaKey: false, altKey: false };

    expect(routeKey({ ...press, key: 'Enter' }, area)).toBe(KeyRoute.Page);
    expect(routeKey({ ...press, key: 'Tab' }, area)).toBe(KeyRoute.Window);
    expect(routeKey({ ...press, key: 'Enter', isComposing: true }, null)).toBe(KeyRoute.Page);
    expect(routeKey({ ...press, key: 'Tab', ctrlKey: true }, null)).toBe(KeyRoute.Page);
  });
});

describe('the pointer', () => {
  it("should give the canvas the window's size before the first paint", () => {
    const { window } = openWindow(new FakeCore(), 2);
    const canvas = window.element.querySelector('canvas')!;

    expect([canvas.style.width, canvas.style.height]).toEqual(['632px', '432px']);
  });

  it('should send window units to the core', () => {
    const { core, window } = openWindow(new FakeCore(), 2);
    const canvas = window.element.querySelector('canvas')!;

    canvas.dispatchEvent(new MouseEvent('pointerdown', { clientX: 100, clientY: 60, button: 0, cancelable: true }));
    canvas.dispatchEvent(new WheelEvent('wheel', { clientX: 100, clientY: 60, deltaY: 100, cancelable: true }));

    expect(core.find('pointer_down')).toEqual([[42, 22]]);
    expect(core.find('wheel')).toEqual([[42, 22, -1]]);
  });
});

describe('the messages', () => {
  it('should hand the due events to the callback as GuiEvent messages', () => {
    const { core, events, runFrame } = openWindow();

    core.events = [
      { window: 4, id: 'name', kind: GuiEventKind.Submit, values: { name: 'bob' } },
      { window: 4, id: null, kind: GuiEventKind.Close, values: {} }
    ];
    runFrame();

    expect(events.every((event) => event instanceof GuiEvent)).toBe(true);
    expect(events.map(({ window, id, kind, values }) => ({ window, id, kind, values }))).toEqual([
      { window: 4, id: 'name', kind: GuiEventKind.Submit, values: { name: 'bob' } },
      { window: 4, id: undefined, kind: GuiEventKind.Close, values: {} }
    ]);
  });

  it('should give the core the protocol ops in their binary codec', () => {
    const { core, window } = openWindow();
    const ops = [new GuiOp.ShowWindow({ window: 4 })];
    const message = new ApplyGuiOps({ ops, censor: [CensorMode.Ip] });
    const encode = (value: ApplyGuiOps): Uint8Array => {
      const writer = new BinaryWriter();

      value.write(writer);

      return writer.getBytes();
    };

    window.apply(message);
    window.apply(ops);

    expect(core.find('apply_protocol')).toEqual([
      [encode(message), 1000],
      [encode(new ApplyGuiOps({ ops })), 1000]
    ]);
  });

  it("should give the core the game's JSON and zipped ops", () => {
    const { core, window } = openWindow();

    window.applyGame(new Uint8Array([1, 2]));

    expect(core.find('apply')).toEqual([['[]', 1000]]);
    expect(core.find('apply_zip')).toEqual([[new Uint8Array([1, 2]), 1000]]);
  });
});
