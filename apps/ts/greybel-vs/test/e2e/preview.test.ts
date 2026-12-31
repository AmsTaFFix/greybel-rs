import * as assert from 'assert';
import * as vscode from 'vscode';
import { ErrorCode } from '@typeport/duplex-core';
import { ChannelError } from '@typeport/duplex-transport';
import { Echo } from 'greybel-io-web';
import { ReadLine } from 'greybel-io-web/program';

import type { FeatureContainer } from '../../src/feature-container';
import { PreviewSourceList } from '../../src/preview/source-list';
import { DebugRecorder } from './support/debug';
import { openPreviewPage } from './support/preview';
import { extensionUnderTest, webviewTabNamed } from './support/webview';
import { TIMEOUT, fixture, waitFor } from './support/workspace';

describe('output preview', function () {
  this.timeout(TIMEOUT);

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

  it('should open the preview as a webview', async () => {
    const command = 'greybel.preview';

    await vscode.commands.executeCommand(command);

    const tab = await webviewTabNamed('Grey Hack Output Preview');

    assert.ok(tab.input instanceof vscode.TabInputWebview);
  });

  it("should open a run's persisted final screen after its source was dropped", async () => {
    const features = (await extensionUnderTest().activate()) as FeatureContainer;
    const runProgram = async (): Promise<void> => {
      const recorder = new DebugRecorder();

      try {
        await recorder.start(fixture('debug/main.src'), false);
        await recorder.awaitEnd();
      } finally {
        recorder.dispose();
      }
    };

    await runProgram();

    const job = features.jobs.records[0]!;
    const sourceId = job.outputSource!;
    const original = features.preview.sources.find((source) => source.id === sourceId);

    assert.ok(original);

    for (let index = 0; index < PreviewSourceList.MAX_SOURCES; index++) await runProgram();

    assert.ok(!features.preview.sources.some((source) => source.id === sourceId));
    assert.ok(job.output?.state !== undefined && job.output.state.length > 0);

    await vscode.commands.executeCommand('greybel.preview', sourceId);

    const readOnlySource = features.preview.sources.find((source) => source.id === sourceId);

    assert.ok(readOnlySource);
    assert.strictEqual(readOnlySource.isActive, false);
    assert.deepStrictEqual(readOnlySource.store().state, job.output.state);
    assert.deepStrictEqual(readOnlySource.entries, []);

    let text = '';

    await waitFor(
      'the restored screen',
      async () => {
        text = (await features.preview.readFrame()).text;

        return text.includes('2\n3');
      },
      () => text
    );
  });

  it('should respond to the program over the webview once the page draws', async () => {
    const { panel, channel } = openPreviewPage();
    const response = channel.send(new ReadLine({ prompt: 'name: ', echo: Echo.Visible }));

    try {
      await assert.rejects(
        response,
        (error: unknown) => error instanceof ChannelError && error.code === ErrorCode.UnhandledMessage
      );
    } finally {
      panel.dispose();
    }
  });
});
