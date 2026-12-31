import * as assert from 'assert';
import type { Memento } from 'vscode';

import { JobProgress, JobReplacement, type JobControl } from '../../src/jobs/job';
import { JobList } from '../../src/jobs/job-list';

class MemoryState implements Memento {
  readonly #values = new Map<string, unknown>();

  keys(): readonly string[] {
    return [...this.#values.keys()];
  }

  get<T>(key: string, defaultValue?: T): T {
    return (this.#values.has(key) ? this.#values.get(key) : defaultValue) as T;
  }

  update(key: string, value: unknown): Thenable<void> {
    this.#values.set(key, value);

    return Promise.resolve();
  }
}

function createCancellation(stopTime = 0) {
  let resolveStart = () => {};

  const start = new Promise<void>((resolve) => (resolveStart = resolve));

  return {
    start,
    task: ({ cancellation }: JobControl) => {
      resolveStart();

      return new Promise<never>((_, reject) => {
        cancellation.onCancellationRequested(() => setTimeout(() => reject(new Error('stopped')), stopTime));
      });
    }
  };
}

describe('the job list', () => {
  it('should cancel the running job of a group and start the new one once it has ended', async () => {
    const jobs = new JobList(new MemoryState());
    const first = createCancellation(50);
    const order: string[] = [];
    const firstResult = jobs.run({ kind: 'build', title: 'first', group: 'build' }, first.task).catch((error) => {
      order.push('first ended');

      return error;
    });

    await first.start;

    const second = await jobs.run({ kind: 'build', title: 'second', group: 'build' }, async () => {
      order.push('second started');

      return 'built';
    });

    assert.ok((await firstResult) instanceof JobReplacement);
    assert.strictEqual(second, 'built');
    assert.deepStrictEqual(order, ['first ended', 'second started']);
    assert.deepStrictEqual(
      jobs.records.map((record) => [record.title, record.outcome]),
      [
        ['second', 'success'],
        ['first', 'replacement']
      ]
    );
  });

  it('should replace a job still waiting for the one it replaces', async () => {
    const jobs = new JobList(new MemoryState());
    const first = createCancellation(50);
    const firstRun = jobs.run({ kind: 'build', title: 'first', group: 'build' }, first.task).catch((error) => error);

    await first.start;

    const secondRun = jobs
      .run({ kind: 'build', title: 'second', group: 'build' }, async () => 'second')
      .catch((error) => error);
    const third = await jobs.run({ kind: 'build', title: 'third', group: 'build' }, async () => 'third');

    assert.ok((await firstRun) instanceof JobReplacement);
    assert.ok((await secondRun) instanceof JobReplacement);
    assert.strictEqual(third, 'third');
  });

  it('should not cancel a job of another group', async () => {
    const jobs = new JobList(new MemoryState());
    const run = jobs.start({ kind: 'run', title: 'program' });

    await jobs.run({ kind: 'build', title: 'build', group: 'build' }, async () => 'built');

    assert.strictEqual(run.cancellation.isCancellationRequested, false);
    run.finish('success');
  });

  it('should record a failure with its text and the last progress of a success', async () => {
    const jobs = new JobList(new MemoryState());

    await jobs
      .run({ kind: 'import', title: 'import', describeFailure: () => 'no message hook' }, async () => {
        throw new Error('raw');
      })
      .catch(() => undefined);
    await jobs.run({ kind: 'build', title: 'build' }, async ({ report }) => {
      report(new JobProgress('Creating files in Grey Hack: 2 of 2', 2, 2));
    });

    assert.deepStrictEqual(
      jobs.records.map((record) => [record.outcome, record.message]),
      [
        ['success', 'Creating files in Grey Hack: 2 of 2'],
        ['failure', 'no message hook']
      ]
    );
  });

  it('should retain the latest ended jobs across restarts', async () => {
    const state = new MemoryState();
    const jobs = new JobList(state);

    for (let index = 0; index < JobList.HISTORY_LENGTH + 2; index++) {
      await jobs.run({ kind: 'build', title: `build ${index}` }, async () => undefined);
    }

    const nextJobs = new JobList(state);

    assert.strictEqual(nextJobs.records.length, JobList.HISTORY_LENGTH);
    assert.strictEqual(nextJobs.records[0]?.title, `build ${JobList.HISTORY_LENGTH + 1}`);
    assert.ok(nextJobs.start({ kind: 'run', title: 'next' }) !== undefined);
    assert.strictEqual(
      new Set(nextJobs.records.map((record) => record.id)).size,
      nextJobs.records.length,
      'the ids of new jobs continue after the existing ones'
    );
  });

  it('should persist serializable details, rerun data, a profile, and output', async () => {
    const state = new MemoryState();
    const jobs = new JobList(state);
    const job = jobs.start({
      kind: 'run',
      title: 'program',
      outputSource: 42,
      details: [{ label: 'Entry', value: 'main.src' }],
      rerun: {
        kind: 'debug',
        configuration: { type: 'greyscript', name: 'program', request: 'launch', program: 'main.src', noDebug: true }
      }
    });

    job.addDetail({ label: 'Ended', value: 'Exited' });
    job.setOutput({ label: 'main.src', data: [0, 1, 2] });
    job.setProfile({
      functions: [
        {
          name: 'f',
          location: { uri: 'file:///project/main.src', line: 1, character: 1 },
          calls: 2,
          totalMicroseconds: 3000,
          selfMicroseconds: 1250,
          waitMicroseconds: 500
        },
        { name: 'print', calls: 1, totalMicroseconds: 20, selfMicroseconds: 20, waitMicroseconds: 0 }
      ]
    });
    job.finish('success');

    assert.ok(JSON.stringify(jobs.records).length > 0);

    const [secondJob] = new JobList(state).records;

    assert.deepStrictEqual(secondJob?.rerun, jobs.records[0]?.rerun);
    assert.strictEqual(secondJob?.outputSource, 42);
    assert.deepStrictEqual(secondJob?.output, { label: 'main.src', data: [0, 1, 2] });
    assert.deepStrictEqual(
      secondJob?.details.map((detail) => detail.label),
      ['Entry', 'Ended', 'Profile']
    );
    assert.strictEqual(secondJob?.profile?.functions[0]?.selfMicroseconds, 1250);
    assert.strictEqual(secondJob?.profile?.functions[1]?.location, undefined);
  });

  it('should save a running job with output as one VS Code cancelled', async () => {
    const state = new MemoryState();
    const jobs = new JobList(state);
    const output = { label: 'run', data: [0, 0, 0, 0] };
    const run = createCancellation();
    const result = jobs.run({ kind: 'run', title: 'running', outputSource: 3 }, run.task).catch((error) => error);

    await run.start;
    assert.strictEqual(new JobList(state).records.length, 0);
    jobs.storeOutput(3, output);

    const [record] = new JobList(state).records;

    assert.deepStrictEqual(
      [record?.title, record?.outcome, record?.message, record?.output],
      ['running', 'cancellation', JobList.INTERRUPTION, output]
    );
    assert.strictEqual(jobs.records[0]?.outcome, undefined);
    jobs.dispose();
    await result;
    assert.deepStrictEqual(
      new JobList(state).records.map((entry) => [entry.title, entry.outcome, entry.message]),
      [['running', 'cancellation', undefined]]
    );
  });
});
