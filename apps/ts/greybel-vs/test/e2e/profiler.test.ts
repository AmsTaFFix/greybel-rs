import * as assert from 'assert';
import { ProfileTable } from 'greybel-runtime';
import * as vscode from 'vscode';

import type { FeatureContainer } from '../../src/feature-container';
import { DebugRecorder, PROGRAM } from './support/debug';
import { extensionUnderTest } from './support/webview';
import { TIMEOUT, fixture, openFixture, waitFor } from './support/workspace';

async function features(): Promise<FeatureContainer> {
  return (await extensionUnderTest().activate()) as FeatureContainer;
}

describe('function profiling', function () {
  this.timeout(TIMEOUT);

  let recorder: DebugRecorder | undefined;

  before(async () => {
    await vscode.workspace
      .getConfiguration('greybel')
      .update('interpreter.useDefaultArgs', true, vscode.ConfigurationTarget.Workspace);
  });

  after(async () => {
    await vscode.workspace
      .getConfiguration('greybel')
      .update('interpreter.useDefaultArgs', undefined, vscode.ConfigurationTarget.Workspace);
    await vscode.workspace
      .getConfiguration('greybel')
      .update('profiler.codeLens', undefined, vscode.ConfigurationTarget.Workspace);
  });

  afterEach(() => {
    recorder?.dispose();
    recorder = undefined;
  });

  it('should retain profile pane data and show CodeLens until the document changes', async () => {
    const program = fixture(PROGRAM);

    recorder = new DebugRecorder();
    await recorder.start(program, false, true);
    await recorder.awaitEnd();

    const extension = await features();
    const job = extension.jobs.records.find((record) => record.profile !== undefined);

    assert.ok(job?.profile, JSON.stringify(extension.jobs.records));
    assert.strictEqual(extension.overview.state.jobs.find((record) => record.id === job.id)?.profile, job.profile);
    assert.ok(
      job.profile.functions.some((item) => item.location === undefined),
      'native functions are in the report'
    );
    assert.ok(job.details.some((detail) => detail.label === 'Profile'));

    const byCalls = new ProfileTable('calls', 'descending').sortFunctions(job.profile.functions);
    const byName = new ProfileTable('name', 'ascending').sortFunctions(job.profile.functions);

    assert.deepStrictEqual(
      byCalls.map((item) => item.calls),
      [...byCalls.map((item) => item.calls)].sort((a, b) => b - a)
    );
    assert.deepStrictEqual(
      byName.map((item) => item.name),
      [...byName.map((item) => item.name)].sort((a, b) => a.localeCompare(b))
    );

    const document = await openFixture(PROGRAM);
    const readLenses = () =>
      vscode.commands.executeCommand<vscode.CodeLens[]>('vscode.executeCodeLensProvider', document.uri, 100);

    await waitFor('the function CodeLens', async () => (await readLenses()).length > 0);

    const lenses = await readLenses();
    const functionLens = lenses.find((lens) => lens.range.start.line === 0);

    assert.ok(functionLens, JSON.stringify(lenses.map((lens) => lens.range)));
    assert.ok(/^Self .+ · Calls 1$/.test(functionLens.command?.title ?? ''), functionLens.command?.title);
    assert.strictEqual(functionLens.command?.command, 'greybel.profiler.showProfile');

    await vscode.workspace
      .getConfiguration('greybel')
      .update('profiler.codeLens', false, vscode.ConfigurationTarget.Workspace);
    assert.deepStrictEqual(await readLenses(), []);
    await vscode.workspace
      .getConfiguration('greybel')
      .update('profiler.codeLens', true, vscode.ConfigurationTarget.Workspace);

    const edit = new vscode.WorkspaceEdit();

    edit.insert(document.uri, new vscode.Position(0, 0), '// Change\n');

    try {
      await vscode.workspace.applyEdit(edit);
      assert.deepStrictEqual(await readLenses(), []);
    } finally {
      const restore = new vscode.WorkspaceEdit();

      restore.delete(document.uri, new vscode.Range(0, 0, 1, 0));
      await vscode.workspace.applyEdit(restore);
      if (document.isDirty) await document.save();
    }
  });
});
