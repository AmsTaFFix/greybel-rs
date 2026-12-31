import * as assert from 'assert';
import * as vscode from 'vscode';

import type { FeatureContainer } from '../../src/feature-container';
import { DebugRecorder, PROGRAM } from './support/debug';
import { RUNS_WEB_ASSEMBLY } from './support/programs';
import { MANIFEST, removeManifest, writeManifest, writeManifestText } from './support/project';
import { extensionUnderTest } from './support/webview';
import { TIMEOUT, fixture, openFixture, waitFor } from './support/workspace';

type Window = typeof vscode.window;

const LAUNCH = 'Invalid greybel.json';
const REASON = 'greybel.json is invalid: line 1, column 15: the input ends before a value';

describe('starting from an invalid greybel.json', function () {
  this.timeout(TIMEOUT);

  const window = vscode.window as { -readonly [K in keyof Window]: Window[K] };
  const { showWarningMessage } = window;
  const warnings: { message: string; items: string[] }[] = [];
  let selection: string | undefined;

  before(async () => {
    const folder = vscode.workspace.workspaceFolders![0]!;

    await vscode.workspace
      .getConfiguration('greybel')
      .update('interpreter.useDefaultArgs', true, vscode.ConfigurationTarget.Workspace);
    await vscode.workspace
      .getConfiguration('launch', folder)
      .update(
        'configurations',
        [{ type: 'greyscript', request: 'launch', name: LAUNCH, program: `\${workspaceFolder}/${PROGRAM}` }],
        vscode.ConfigurationTarget.WorkspaceFolder
      );
    // Settings synchronization warns of an invalid greybel.json on its own.
    window.showWarningMessage = (async (message: string, ...items: string[]) => {
      if (message.startsWith("Couldn't")) warnings.push({ message, items });

      return selection;
    }) as Window['showWarningMessage'];
  });

  after(async () => {
    window.showWarningMessage = showWarningMessage;
    await vscode.workspace
      .getConfiguration('greybel')
      .update('interpreter.useDefaultArgs', undefined, vscode.ConfigurationTarget.Workspace);
    await vscode.workspace
      .getConfiguration('launch', vscode.workspace.workspaceFolders![0]!)
      .update('configurations', undefined, vscode.ConfigurationTarget.WorkspaceFolder);
    await removeManifest();
    await vscode.commands.executeCommand('workbench.action.closeAllEditors');
  });

  it('should cancel runs, debugging, builds and imports with a warning, and run once the file is fixed', async () => {
    const features = (await extensionUnderTest().activate()) as FeatureContainer;
    const lastJob = features.jobs.records[0]?.id ?? -1;
    let sessionCount = 0;
    let adapterCount = 0;
    const listeners = [
      vscode.debug.onDidStartDebugSession(() => sessionCount++),
      vscode.debug.registerDebugAdapterTrackerFactory('greyscript', {
        createDebugAdapterTracker: () => {
          adapterCount++;

          return undefined;
        }
      })
    ];
    const recorder = new DebugRecorder();

    await writeManifestText('{ "entries": [');

    try {
      // In tests, VS Code's dialog for a failed launch rejects `startDebugging`.
      assert.strictEqual(await vscode.debug.startDebugging(vscode.workspace.workspaceFolders![0], LAUNCH), false);

      await openFixture(PROGRAM);
      await features.overview.receive({ type: 'run', command: 'greybel.debug.runRootFile' });
      await vscode.commands.executeCommand('greybel.buildRootFile', fixture(PROGRAM));
      // The WebAssembly programs can't import into Grey Hack.
      if (!RUNS_WEB_ASSEMBLY) await vscode.commands.executeCommand('greybel.import', fixture(PROGRAM));

      assert.deepStrictEqual(
        warnings.map((warning) => [warning.message, ...warning.items]),
        ["Couldn't debug", "Couldn't run", "Couldn't build", ...(RUNS_WEB_ASSEMBLY ? [] : ["Couldn't import"])].map(
          (prefix) => [`${prefix}: ${REASON}`, 'Go to error']
        )
      );
      assert.deepStrictEqual([sessionCount, adapterCount], [0, 0]);
      assert.strictEqual(vscode.debug.activeDebugSession, undefined);
      assert.deepStrictEqual(
        features.jobs.records.filter((record) => record.id > lastJob),
        []
      );

      selection = 'Go to error';
      assert.strictEqual(
        await vscode.commands.executeCommand('greybel.debug.debugFileFromContext', fixture(PROGRAM)),
        false
      );
      await waitFor(
        'greybel.json at its error',
        () => {
          const editor = vscode.window.activeTextEditor;

          return (
            editor?.document.uri.toString() === fixture(MANIFEST).toString() &&
            editor.selection.active.isEqual(new vscode.Position(0, 14))
          );
        },
        () =>
          `${vscode.window.activeTextEditor?.document.uri.toString()} at ${JSON.stringify(vscode.window.activeTextEditor?.selection.active)}`
      );
      assert.deepStrictEqual([sessionCount, adapterCount], [0, 0]);

      selection = undefined;
      await writeManifest({});
      await recorder.start(fixture(PROGRAM), false);
      await recorder.awaitEnd();

      assert.strictEqual(features.jobs.records[0]?.outcome, 'success', features.jobs.records[0]?.message);
      assert.strictEqual(warnings.length, RUNS_WEB_ASSEMBLY ? 4 : 5);
    } finally {
      recorder.dispose();
      for (const listener of listeners) listener.dispose();
    }
  });
});
