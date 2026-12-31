import * as assert from 'assert';
import { Output } from 'greybel-io-web';

import { PreviewSource, PreviewSourceList } from '../../src/preview/source-list';

function print(text: string): Output {
  return new Output.Print({ text, newLine: true, replace: false });
}

function createList(): PreviewSourceList {
  return new PreviewSourceList({ handleEntries: () => {}, handleTerminalSize: () => {}, handleChange: () => {} });
}

describe('the output preview sources', () => {
  it('should show the newest source and number a second one of a running name', () => {
    const list = createList();

    const first = list.create('main.src', undefined);
    const second = list.create('main.src', undefined);

    assert.deepStrictEqual(
      list.sources.map((source) => source.label),
      ['main.src', 'main.src #2']
    );
    assert.strictEqual(list.currentSource, second);

    first.end();
    second.end();

    assert.strictEqual(list.create('main.src', undefined).label, 'main.src');
  });

  it('should retain the output across a clear until it reads the screen, which takes its place', async () => {
    const list = createList();
    const source = list.create('main.src', undefined);
    const describe = (entries: Output[]) =>
      entries.map((entry) => (entry instanceof Output.Print ? entry.text : 'clear'));

    source.show([print('a'), print('b')]);
    source.show([new Output.Clear(), print('c')]);
    assert.deepStrictEqual(describe(source.entries), ['a', 'b', 'clear', 'c']);

    source.attachScreenReader({ readScreen: () => Promise.resolve([print('screen')]) });
    await source.readScreen();
    source.show([print('d')]);
    assert.deepStrictEqual(describe(source.state), ['screen']);
    assert.deepStrictEqual(describe(source.entries), ['d']);

    const readOnlySource = createList().restore(42, source.store());

    assert.strictEqual(readOnlySource.isActive, false);
    assert.deepStrictEqual(describe(readOnlySource.state), ['screen']);
    assert.deepStrictEqual(describe(readOnlySource.entries), ['d']);
  });

  it('should store a print that the terminal extension regrouped with the text the program printed', () => {
    const source = createList().create('main.src', undefined);

    source.show([new Output.Print({ text: 'commands', newLine: true, replace: false, original: 'request' })]);

    const [entry] = createList().restore(42, source.store()).entries;

    assert.ok(entry instanceof Output.Print);
    assert.deepStrictEqual([entry.text, entry.original], ['commands', 'request']);
  });

  it('should read the screen once its printed text outgrows the state and retain the output shown since', async () => {
    const list = createList();
    const source = list.create('main.src', undefined);
    const reads: ((state: Output[]) => void)[] = [];

    source.attachScreenReader({ readScreen: () => new Promise((resolve) => reads.push(resolve)) });
    source.show([print('a')]);
    assert.strictEqual(reads.length, 0);
    source.show([print('b'.repeat(PreviewSource.READ_UTF16_UNITS))]);
    source.show([print('c'.repeat(PreviewSource.READ_UTF16_UNITS))]);
    assert.strictEqual(reads.length, 1);

    const read = source.readScreen();

    reads[0]!([print('screen')]);
    await read;
    assert.strictEqual(source.state.length, 1);
    assert.deepStrictEqual(
      source.entries.map((entry) => (entry instanceof Output.Print ? entry.text[0] : 'clear')),
      ['c']
    );
  });

  it('should drop the oldest ended sources past the most it stores', () => {
    const list = createList();

    const activeSource = list.create('server.src', undefined);

    for (let index = 0; index < PreviewSourceList.MAX_SOURCES + 3; index++) {
      list.create(`job${index}.src`, undefined).end();
    }

    assert.strictEqual(list.sources.length, PreviewSourceList.MAX_SOURCES);
    assert.ok(list.sources.includes(activeSource), 'a running source stays');
    assert.strictEqual(list.sources.at(-1)?.label, `job${PreviewSourceList.MAX_SOURCES + 2}.src`);
  });
});
