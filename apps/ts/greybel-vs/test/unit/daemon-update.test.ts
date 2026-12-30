import * as assert from 'assert';
import { DaemonAccess, DaemonHost, type DaemonUpdater, type UpdateResult } from 'greybel-daemon-client';

import { DaemonUpdate } from '../../src/doctor/daemon-update';
import { FakeUpdater } from './support/fake-updater';

describe('the update of the daemon', () => {
  const { openUpdater } = DaemonHost;
  let questions: Array<[string, string[]]>;

  beforeEach(() => {
    questions = [];
  });

  afterEach(() => {
    DaemonHost.openUpdater = openUpdater;
  });

  function run(updater: DaemonUpdater, isStopAllowed: boolean): Promise<UpdateResult> {
    DaemonHost.openUpdater = () => Promise.resolve(updater);

    return new DaemonUpdate(
      () => new DaemonAccess(FakeUpdater.PORT, `${FakeUpdater.PORT}.token`),
      (message, tasks) => {
        questions.push([message, tasks.map((task) => `${task.id} ${task.title}`)]);

        return Promise.resolve(isStopAllowed);
      }
    ).run('1.0.4', () => {});
  }

  it("should not ask when the daemon's programs update it", async () => {
    const updater = new FakeUpdater();

    assert.strictEqual(await run(updater, false), FakeUpdater.RESULT);
    assert.deepStrictEqual([updater.calls, updater.isClosed, questions], [[['1.0.4', '^1.0.4', false]], true, []]);
  });

  it('should stop running tasks after consent', async () => {
    const updater = new FakeUpdater(FakeUpdater.BUSY);

    assert.strictEqual(await run(updater, true), FakeUpdater.RESULT);
    assert.deepStrictEqual(
      [updater.calls.map(([, , force]) => force), updater.isClosed, questions],
      [[false, true], true, [[FakeUpdater.BUSY.message, ['2 greybel run', '3 Build (main.src)']]]]
    );
  });

  it('should keep running tasks without consent', async () => {
    const updater = new FakeUpdater(FakeUpdater.BUSY);

    await assert.rejects(run(updater, false), FakeUpdater.BUSY);
    assert.deepStrictEqual([updater.calls.length, updater.isClosed, questions.length], [1, true, 1]);
  });

  it('should not ask when the update fails for another reason', async () => {
    const updater = new FakeUpdater(FakeUpdater.ABSENT_RELEASE);

    await assert.rejects(run(updater, true), FakeUpdater.ABSENT_RELEASE);
    assert.deepStrictEqual([updater.calls.length, updater.isClosed, questions], [1, true, []]);
  });
});
