import * as assert from 'assert';

import { EntryChoice } from '../../src/project/entry-choice';

const MAIN = 'file:///project/main.src';
const TOOL = 'file:///project/tool.src';
const TEST = 'file:///project/test.src';

describe('EntryChoice', function () {
  it('should run the first entry without a stored choice', function () {
    assert.strictEqual(new EntryChoice([MAIN, TOOL]).runEntry, MAIN);
  });

  it('should run the stored entry', function () {
    assert.strictEqual(new EntryChoice([MAIN, TOOL], { runEntry: TOOL }).runEntry, TOOL);
  });

  it('should run the first entry once greybel.json no longer has the stored one', function () {
    const choice = new EntryChoice([MAIN], { runEntry: TOOL });

    assert.strictEqual(choice.runEntry, MAIN);
    assert.deepStrictEqual(choice.createRecord(), {});
  });

  it('should have no entry to run without entries', function () {
    assert.strictEqual(new EntryChoice([], { runEntry: TOOL }).runEntry, undefined);
  });

  it('should record a selected entry of greybel.json only', function () {
    const choice = new EntryChoice([MAIN, TOOL]);

    assert.deepStrictEqual(choice.createRecord({ runEntry: TOOL }), { runEntry: TOOL });
    assert.deepStrictEqual(choice.createRecord({ runEntry: 'file:///project/missing.src' }), {});
  });

  it('should build every entry without a stored choice', function () {
    assert.deepStrictEqual(new EntryChoice([MAIN, TOOL]).buildEntries, [MAIN, TOOL]);
  });

  it('should build the entries that are not excluded, and entries added later', function () {
    const choice = new EntryChoice([MAIN, TOOL, TEST], new EntryChoice([MAIN, TOOL]).createBuildRecord([TOOL]));

    assert.deepStrictEqual(choice.buildEntries, [TOOL, TEST]);
  });

  it('should drop the entries greybel.json no longer has from the stored choice', function () {
    const choice = new EntryChoice([TOOL], { runEntry: MAIN, buildExclusions: [MAIN, TEST] });

    assert.deepStrictEqual(choice.buildEntries, [TOOL]);
    assert.deepStrictEqual(choice.createRecord(), {});
  });

  it('should build every entry when the build set ends up empty', function () {
    const choice = new EntryChoice([MAIN, TOOL]);

    assert.deepStrictEqual(new EntryChoice([MAIN, TOOL], choice.createBuildRecord([])).buildEntries, [MAIN, TOOL]);
    assert.deepStrictEqual(new EntryChoice([TOOL], { buildExclusions: [TOOL] }).buildEntries, [TOOL]);
  });

  it('should keep the entry that runs when the build set changes', function () {
    const choice = new EntryChoice([MAIN, TOOL], { runEntry: TOOL });

    assert.deepStrictEqual(choice.createBuildRecord([MAIN]), { runEntry: TOOL, buildExclusions: [TOOL] });
  });
});
