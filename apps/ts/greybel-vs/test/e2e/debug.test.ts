import * as assert from 'assert';
import * as vscode from 'vscode';

import type { FeatureContainer } from '../../src/feature-container';
import { DebugRecorder, LOOP, PROGRAM } from './support/debug';
import { removeManifest, writeManifest } from './support/project';
import { extensionUnderTest } from './support/webview';
import { TIMEOUT, fixture } from './support/workspace';

describe('debugging in the runtime', function () {
  this.timeout(TIMEOUT);

  let recorder: DebugRecorder;

  before(async () => {
    await vscode.workspace
      .getConfiguration('greybel')
      .update('interpreter.useDefaultArgs', true, vscode.ConfigurationTarget.Workspace);
  });

  after(async () => {
    await vscode.workspace
      .getConfiguration('greybel')
      .update('interpreter.useDefaultArgs', undefined, vscode.ConfigurationTarget.Workspace);
  });

  beforeEach(() => {
    recorder = new DebugRecorder();
  });

  afterEach(() => {
    vscode.debug.removeBreakpoints(vscode.debug.breakpoints);
    recorder.dispose();
  });

  it('should run a program to its end', async () => {
    await recorder.start(fixture(PROGRAM), false);

    await recorder.awaitEnd();

    assert.deepStrictEqual(recorder.stops, []);

    const features = (await extensionUnderTest().activate()) as FeatureContainer;
    const job = features.jobs.records[0];

    assert.strictEqual(job?.kind, 'run');
    assert.strictEqual(job?.details.find((detail) => detail.label === 'Entry')?.value, 'debug/main.src');
    assert.strictEqual(job?.details.find((detail) => detail.label === 'Mode')?.value, 'Run');
    assert.strictEqual(job?.details.find((detail) => detail.label === 'Ended')?.value, 'Exited');
    assert.ok(/^Simulated, seed /.test(job?.details.find((detail) => detail.label === 'Environment')?.value ?? ''));
    assert.strictEqual(job?.rerun?.kind, 'debug');
  });

  it('should rerun the stored launch configuration', async () => {
    await recorder.start(fixture(PROGRAM), false);
    await recorder.awaitEnd();

    const features = (await extensionUnderTest().activate()) as FeatureContainer;
    const first = features.jobs.records[0]!;

    recorder.dispose();
    recorder = new DebugRecorder();
    await features.overview.rerun(first.id);
    await recorder.awaitEnd();

    const second = features.jobs.records[0]!;

    assert.notStrictEqual(second.id, first.id);
    assert.deepStrictEqual(second.rerun, first.rerun);
    assert.strictEqual(second.outcome, 'success');
  });

  describe("with a launch configuration's manifestProfile", function () {
    const settings = () => vscode.workspace.getConfiguration('greybel');
    const program = () => fixture('debug/profile.src');
    const window = vscode.window as { -readonly [K in keyof typeof vscode.window]: (typeof vscode.window)[K] };
    const { showErrorMessage, showWarningMessage } = window;

    before(async () => {
      await writeManifest({
        run: { seed: 'base', variables: { values: { MODE: 'base' } } },
        profiles: {
          chosen: { run: { seed: 'chosen', variables: { values: { MODE: 'chosen' } } } },
          other: { run: { variables: { values: { MODE: 'other' } } } }
        }
      });
      await settings().update('profile', 'other', vscode.ConfigurationTarget.Workspace);
    });

    after(async () => {
      window.showErrorMessage = showErrorMessage;
      window.showWarningMessage = showWarningMessage;
      await settings().update('profile', undefined, vscode.ConfigurationTarget.Workspace);
      await removeManifest();
    });

    it('should run with that greybel.json profile instead of greybel.profile', async () => {
      vscode.debug.addBreakpoints([
        new vscode.SourceBreakpoint(new vscode.Location(program(), new vscode.Position(1, 0)))
      ]);
      await recorder.start(program(), true, false, 'chosen');

      const stop = await recorder.awaitStop();
      const session = recorder.session();
      const { stackFrames } = await session.customRequest('stackTrace', { threadId: stop.threadId });
      const { scopes } = await session.customRequest('scopes', { frameId: stackFrames[0].id });
      const { variables } = await session.customRequest('variables', {
        variablesReference: scopes[0].variablesReference
      });

      await session.customRequest('continue', { threadId: stop.threadId });
      await recorder.awaitEnd();

      const features = (await extensionUnderTest().activate()) as FeatureContainer;
      const job = features.jobs.records[0];
      const mode = variables.find((variable: { name: string }) => variable.name === 'mode');

      assert.strictEqual(mode?.value.replace(/"/g, ''), 'chosen');
      assert.strictEqual(job?.details.find((detail) => detail.label === 'greybel.json profile')?.value, 'chosen');
      assert.ok(
        job?.details.find((detail) => detail.label === 'Environment')?.value.startsWith('Simulated, seed chosen,')
      );
      assert.strictEqual(
        (job?.rerun?.kind === 'debug' ? job.rerun.configuration : undefined)?.manifestProfile,
        'chosen'
      );
    });

    it('should refuse an unknown profile as it refuses an unknown greybel.profile', async () => {
      const failures: string[] = [];
      const record = (async (message: string) => {
        if (message.startsWith("Couldn't")) failures.push(message);

        return undefined;
      }) as typeof window.showErrorMessage;

      window.showErrorMessage = record;
      window.showWarningMessage = record;

      await assert.rejects(recorder.start(program(), false, false, 'missing'));
      await settings().update('profile', 'missing', vscode.ConfigurationTarget.Workspace);
      await assert.rejects(recorder.start(program(), false));

      assert.strictEqual(failures.length, 2, failures.join('\n'));
      // The browser's assert has no `match`.
      assert.ok(/^Couldn't run: .*missing/.test(failures[0]!), failures[0]);
      assert.strictEqual(failures[0], failures[1]);
    });
  });

  it('should take breakpoints set once the program has ended, unverified', async () => {
    const program = fixture(PROGRAM);

    await recorder.start(program, true);
    await recorder.awaitProgramEnd();

    const { breakpoints } = await recorder.session().customRequest('setBreakpoints', {
      source: { path: program.scheme === 'file' ? program.fsPath : program.toString() },
      breakpoints: [{ line: 3 }]
    });

    assert.deepStrictEqual(
      breakpoints.map((breakpoint: { verified: boolean; line: number }) => [breakpoint.verified, breakpoint.line]),
      [[false, 3]]
    );
    await recorder.awaitEnd();
  });

  it('should stop at a breakpoint and show the call stack and its variables', async () => {
    const program = fixture(PROGRAM);

    vscode.debug.addBreakpoints([new vscode.SourceBreakpoint(new vscode.Location(program, new vscode.Position(2, 0)))]);
    await recorder.start(program, true);

    const stop = await recorder.awaitStop();
    const session = recorder.session();
    const { stackFrames } = await session.customRequest('stackTrace', { threadId: stop.threadId });
    const { scopes } = await session.customRequest('scopes', { frameId: stackFrames[0].id });
    const { variables } = await session.customRequest('variables', {
      variablesReference: scopes[0].variablesReference
    });

    await session.customRequest('continue', { threadId: stop.threadId });
    await recorder.awaitEnd();

    assert.strictEqual(stop.reason, 'breakpoint');
    assert.deepStrictEqual(
      stackFrames.map((frame: { name: string; line: number }) => [frame.name, frame.line]),
      [
        ['f', 3],
        ['main.src', 6]
      ]
    );
    assert.deepStrictEqual(
      variables.map((variable: { name: string; value: string }) => [variable.name, variable.value]),
      [
        ['x', '1'],
        ['y', '2']
      ]
    );
  });

  it('should step into a call and out of it', async () => {
    const program = fixture(PROGRAM);

    vscode.debug.addBreakpoints([new vscode.SourceBreakpoint(new vscode.Location(program, new vscode.Position(5, 0)))]);
    await recorder.start(program, true);

    const stop = await recorder.awaitStop();
    const session = recorder.session();

    await session.customRequest('stepIn', { threadId: stop.threadId });

    const into = await recorder.awaitStop();
    const intoFrames = await session.customRequest('stackTrace', { threadId: stop.threadId });

    await session.customRequest('stepOut', { threadId: stop.threadId });

    const out = await recorder.awaitStop();
    const outFrames = await session.customRequest('stackTrace', { threadId: stop.threadId });

    await session.customRequest('continue', { threadId: stop.threadId });
    await recorder.awaitEnd();

    assert.deepStrictEqual([into.reason, out.reason], ['step', 'step']);
    assert.strictEqual(intoFrames.stackFrames[0].line, 2);
    assert.strictEqual(outFrames.stackFrames[0].line, 7);
  });

  it('should evaluate an expression where the program stopped', async () => {
    const program = fixture(PROGRAM);

    vscode.debug.addBreakpoints([new vscode.SourceBreakpoint(new vscode.Location(program, new vscode.Position(2, 0)))]);
    await recorder.start(program, true);

    const stop = await recorder.awaitStop();
    const session = recorder.session();
    const { stackFrames } = await session.customRequest('stackTrace', { threadId: stop.threadId });
    const evaluation = await session.customRequest('evaluate', {
      expression: 'y * 21',
      frameId: stackFrames[0].id,
      context: 'repl'
    });

    await session.customRequest('continue', { threadId: stop.threadId });
    await recorder.awaitEnd();

    assert.strictEqual(evaluation.result, '42');
  });

  it('should pause a program running a loop, and terminate it', async () => {
    await recorder.start(fixture(LOOP), true);

    const session = recorder.session();

    await session.customRequest('pause', { threadId: 1 });

    const stop = await recorder.awaitStop();
    const { stackFrames } = await session.customRequest('stackTrace', { threadId: stop.threadId });

    await vscode.debug.stopDebugging(session);
    await recorder.awaitEnd();

    assert.strictEqual(stop.reason, 'pause');
    assert.ok([1, 2, 3, 4].includes(stackFrames[0].line), `stopped at line ${stackFrames[0].line}`);
  });

  it('should stop by a condition, log a logpoint and set a variable', async () => {
    const program = fixture(PROGRAM);
    const at = (line: number) => new vscode.Location(program, new vscode.Position(line - 1, 0));

    vscode.debug.addBreakpoints([
      new vscode.SourceBreakpoint(at(2), true, 'x > 1'),
      new vscode.SourceBreakpoint(at(6), true, undefined, undefined, 'a is {a}'),
      new vscode.SourceBreakpoint(at(7))
    ]);
    await recorder.start(program, true);

    const stop = await recorder.awaitStop();
    const session = recorder.session();
    const { stackFrames } = await session.customRequest('stackTrace', { threadId: stop.threadId });
    const { scopes } = await session.customRequest('scopes', { frameId: stackFrames[0].id });
    const set = await session.customRequest('setVariable', {
      variablesReference: scopes[0].variablesReference,
      name: 'b',
      value: 'b * 10'
    });
    const evaluation = await session.customRequest('evaluate', {
      expression: '[a, b]',
      frameId: stackFrames[0].id,
      context: 'repl'
    });
    const { variables: items } = await session.customRequest('variables', {
      variablesReference: evaluation.variablesReference
    });

    await session.customRequest('continue', { threadId: stop.threadId });
    await recorder.awaitEnd();

    assert.strictEqual(stackFrames[0].line, 7);
    assert.deepStrictEqual(recorder.stops.length, 1);
    assert.deepStrictEqual(recorder.logs, ['a is 1']);
    assert.strictEqual(set.value, '20');
    assert.deepStrictEqual(
      items.map((item: { name: string; value: string }) => [item.name, item.value]),
      [
        ['0', '1'],
        ['1', '20']
      ]
    );
  });
});
