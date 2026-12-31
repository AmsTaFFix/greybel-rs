import * as assert from 'assert';
import * as vscode from 'vscode';

import type { FeatureContainer } from '../../src/feature-container';
import { DebugRecorder } from './support/debug';
import { extensionUnderTest } from './support/webview';
import { TIMEOUT, fixture } from './support/workspace';

describe('run features', function () {
  this.timeout(TIMEOUT);

  before(async () => {
    const configuration = vscode.workspace.getConfiguration('greybel');

    await configuration.update('interpreter.useDefaultArgs', true, vscode.ConfigurationTarget.Workspace);
    await configuration.update('features', [], vscode.ConfigurationTarget.Workspace);
  });

  after(async () => {
    const configuration = vscode.workspace.getConfiguration('greybel');

    await configuration.update('features', undefined, vscode.ConfigurationTarget.Workspace);
    await configuration.update('interpreter.useDefaultArgs', undefined, vscode.ConfigurationTarget.Workspace);
    await vscode.workspace.fs.delete(fixture('greybel.json')).then(undefined, () => undefined);
  });

  it('should run with a vanilla terminal when greybel.features excludes the terminal extension', async () => {
    const features = (await extensionUnderTest().activate()) as FeatureContainer;

    await vscode.commands.executeCommand('greybel.preview');

    let size: ReturnType<FeatureContainer['preview']['getTerminalSize']> = undefined;

    for (let attempt = 0; attempt < 100; attempt++) {
      size = features.preview.getTerminalSize();
      if (size !== undefined) break;
      await new Promise((resolve) => setTimeout(resolve, 50));
    }

    assert.ok(size, 'the preview reported its text area size');

    const recorder = new DebugRecorder();

    try {
      await recorder.start(fixture('run-features.src'), false);

      while (!(await features.preview.readFrame()).text.includes('Press any key to continue')) {
        await new Promise((resolve) => setTimeout(resolve, 50));
      }

      const end = recorder.awaitEnd();
      let isComplete = false;

      void end.then(() => (isComplete = true));

      while (!isComplete) {
        const terminal = vscode.window.terminals.filter((candidate) => candidate.name === 'greybel').at(-1);

        terminal?.sendText('\r', false);
        await Promise.race([end, new Promise((resolve) => setTimeout(resolve, 2000))]);
      }
    } finally {
      recorder.dispose();
    }

    const job = features.jobs.records[0]!;
    const source = features.preview.sources.find((candidate) => candidate.id === job.outputSource);

    assert.ok(source);

    let text = '';

    for (let attempt = 0; attempt < 400; attempt++) {
      text = (await features.preview.readFrame()).text;
      if (text.includes('available')) break;
      await new Promise((resolve) => setTimeout(resolve, 50));
    }

    assert.ok(text.includes('available 0'), text);
    assert.ok(!text.includes('available 1'), text);
  });
});
