import * as assert from 'assert';
import type { Output } from 'greybel-io-web';
import * as vscode from 'vscode';

import type { FeatureContainer } from '../../src/feature-container';
import type { ScriptWindowPanel } from '../../src/script-window/panel';
import { DebugRecorder } from './support/debug';
import { extensionUnderTest, webviewTabNamed } from './support/webview';
import { TIMEOUT, fixture, waitFor } from './support/workspace';

describe('script windows', function () {
  this.timeout(TIMEOUT);

  let features: FeatureContainer;
  let recorder: DebugRecorder;

  before(async () => {
    features = (await extensionUnderTest().activate()) as FeatureContainer;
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

  afterEach(async () => {
    vscode.debug.removeBreakpoints(vscode.debug.breakpoints);
    if (vscode.debug.activeDebugSession !== undefined) {
      await vscode.debug.stopDebugging(vscode.debug.activeDebugSession);
    }

    recorder.dispose();
  });

  function readOutput(): string {
    const source = features.preview.sources.find(
      (candidate) => candidate.id === features.jobs.records[0]?.outputSource
    );

    // The extension's bundle has its own `Output` classes.
    return [...(source?.state ?? []), ...(source?.entries ?? [])]
      .map((entry) => (entry as Partial<Output.Print>).text ?? '')
      .join('\n');
  }

  async function awaitOutput(text: string): Promise<void> {
    await waitFor(
      `the program to print ${JSON.stringify(text)}`,
      () => readOutput().includes(text),
      () =>
        JSON.stringify({
          output: readOutput(),
          job: features.jobs.records[0]?.title,
          source: features.jobs.records[0]?.outputSource,
          sources: features.preview.sources.map((source) => [source.id, source.state.length, source.entries.length])
        })
    );
  }

  async function awaitWindow(title: string): Promise<ScriptWindowPanel> {
    let panel: ScriptWindowPanel | undefined;

    await waitFor(
      `the ${title} window's panel`,
      () => (panel = features.scriptWindows.panels.find((candidate) => candidate.title === title)) !== undefined
    );
    await waitFor(
      `the ${title} window on its page`,
      async () => (await panel!.readDescription()).isShown,
      async () => panel!.failure ?? (await panel!.readDescription()).dump
    );

    return panel!;
  }

  async function perform(panel: ScriptWindowPanel, action: Parameters<ScriptWindowPanel['perform']>[0]): Promise<void> {
    assert.strictEqual(await panel.perform(action), null);
  }

  it("should show a program's window in a panel, take typing and a click, and send close when its tab closes", async () => {
    await recorder.start(fixture('script-window/form.src'), false);

    const panel = await awaitWindow('Form');
    const tab = await webviewTabNamed('Form');

    assert.ok((await panel.readDescription()).dump.includes('bob'));
    assert.ok(tab.isActive);

    await perform(panel, { set: { values: [['name', 'bob!']] } });
    await perform(panel, { click: { id: 'ok' } });
    await awaitOutput('click bob!');

    await vscode.window.tabGroups.close(tab);
    await awaitOutput('close bob!');
    await recorder.awaitEnd();

    assert.ok(panel.isDisposed);
    assert.deepStrictEqual(features.scriptWindows.panels, []);
  });

  it('should dispose the panel when the program closes its window', async () => {
    await recorder.start(fixture('script-window/closing.src'), false);

    const panel = await awaitWindow('Closing');

    await perform(panel, { click: { id: 'close' } });
    await awaitOutput('closed by close');
    await waitFor('the panel to close', () => panel.isDisposed);

    assert.strictEqual(features.jobs.records[0]?.outcome, undefined);
  });

  it('should keep the panel while the program is paused, deliver its events after, and close it at the end', async () => {
    const program = fixture('script-window/paused.src');

    vscode.debug.addBreakpoints([new vscode.SourceBreakpoint(new vscode.Location(program, new vscode.Position(4, 0)))]);
    await recorder.start(program, true);

    const stop = await recorder.awaitStop();

    // VS Code loads the panel's page when its tab becomes visible.
    await waitFor("the Paused window's panel", () => features.scriptWindows.panels.length > 0);
    await waitFor(
      'the paused source',
      () => vscode.window.activeTextEditor?.document.uri.toString() === program.toString()
    );
    features.scriptWindows.panels[0]!.reveal();

    const panel = await awaitWindow('Paused');

    await perform(panel, { click: { id: 'ok' } });
    await new Promise((resolve) => setTimeout(resolve, 500));

    assert.ok(!panel.isDisposed);
    assert.ok(!readOutput().includes('after the pause'));

    await recorder.session().customRequest('continue', { threadId: stop.threadId });
    await awaitOutput('after the pause click');

    assert.ok(!panel.isDisposed);

    await vscode.debug.stopDebugging(recorder.session());
    await recorder.awaitEnd();
    await waitFor('the panel to close', () => panel.isDisposed);
  });
});
