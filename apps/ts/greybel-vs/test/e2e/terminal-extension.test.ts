import * as assert from 'assert';
import * as vscode from 'vscode';
import { Output } from 'greybel-io-web';

import type { FeatureContainer } from '../../src/feature-container';
import type { FrameDescription } from '../../src/preview/preview.provider.generated';
import { PreviewSource } from '../../src/preview/source-list';
import { DebugRecorder } from './support/debug';
import { UnusedPort } from './support/port';
import { extensionUnderTest } from './support/webview';
import { TIMEOUT, fixture, waitFor } from './support/workspace';

describe('the preview terminal extension', function () {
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

  it('should report availability and size, carry scene placements and replace text', async () => {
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
      await recorder.start(fixture('terminal-extension.src'), false);
      await recorder.awaitEnd();
    } finally {
      recorder.dispose();
    }

    const job = features.jobs.records[0]!;
    const source = features.preview.sources.find((candidate) => candidate.id === job.outputSource);

    assert.ok(source);

    let frame: FrameDescription | undefined;

    for (let attempt = 0; attempt < 400; attempt++) {
      frame = await features.preview.readFrame();
      if (frame.placements.length > 0) break;
      await new Promise((resolve) => setTimeout(resolve, 50));
    }

    assert.ok(frame);

    const text = frame.text;

    assert.ok(text.includes('available 1'), text);

    const sizeMatch = /(?:^|\n)size (\d+)x(\d+)(?:\n|$)/.exec(text);

    assert.ok(sizeMatch, text);

    const launchSize = { width: Number(sizeMatch[1]), height: Number(sizeMatch[2]) };

    assert.ok(text.includes(`text size ${launchSize.width}x${launchSize.height - 44}`), text);
    assert.ok(text.includes('replaced'), text);
    assert.ok(!text.includes('replace me'), text);
    assert.ok(!text.includes('\x1b]gb;'), text);
    assert.strictEqual(frame.placements.length, 1, text);
    assert.ok(frame.meshCount > 0, text);

    const viewSize = features.preview.getTerminalSize();

    assert.ok(viewSize);

    const { region } = frame;

    assert.ok(region);
    assert.deepStrictEqual(
      { y: region.y, width: region.width, height: region.height, textY: region.textY, textHeight: region.textHeight },
      {
        y: 0,
        width: viewSize.width,
        height: 28,
        textY: 44,
        textHeight: viewSize.height - 44
      }
    );

    const placement = frame.placements[0]!;

    assert.deepStrictEqual(
      {
        id: placement.id,
        version: placement.version,
        x: placement.x,
        y: placement.y,
        width: placement.width,
        height: placement.height,
        scale: placement.scale,
        rgba: Array.from(placement.rgba)
      },
      {
        id: 1,
        version: 1n,
        x: 20,
        y: 20,
        width: 2,
        height: 2,
        scale: 4,
        rgba: Array.from({ length: 4 }, () => [0, 255, 0, 255]).flat()
      }
    );
  });

  it("should read the frame of a scene larger than the preview's terminal, shrunk to fit and centered", async () => {
    const features = (await extensionUnderTest().activate()) as FeatureContainer;

    await vscode.commands.executeCommand('greybel.preview');

    const recorder = new DebugRecorder();

    try {
      await recorder.start(fixture('large-scene.src'), false);
      await recorder.awaitEnd();
    } finally {
      recorder.dispose();
    }

    let frame: FrameDescription | undefined;

    for (let attempt = 0; attempt < 400; attempt++) {
      frame = await features.preview.readFrame();
      if (frame.placements.length > 0 && frame.text.includes('shown')) break;
      await new Promise((resolve) => setTimeout(resolve, 50));
    }

    assert.ok(frame?.region, frame?.text);

    const viewSize = features.preview.getTerminalSize();

    assert.ok(viewSize);

    const placement = frame.placements[0]!;
    const limit = viewSize.height - 50;
    const factor = Math.min(viewSize.width / 2048, limit / 1024);
    const regionHeight = Math.min(1024, limit);

    assert.ok(factor < 1, `the preview's terminal is ${viewSize.width}x${viewSize.height}`);
    assert.deepStrictEqual([placement.width, placement.height, placement.rgba.length], [512, 256, 512 * 256 * 4]);
    assert.ok(Math.abs(placement.scale - 4 * factor) < 0.001, String(placement.scale));
    assert.ok(Math.abs(placement.x - Math.floor((viewSize.width - 2048 * factor) / 2)) <= 1, String(placement.x));
    assert.ok(Math.abs(placement.y - Math.floor((regionHeight - 1024 * factor) / 2)) <= 1, String(placement.y));
    assert.ok(Math.abs(frame.region.height - regionHeight) < 0.01, String(frame.region.height));
  });

  it("should let the preview of an in-game run started without a preview follow the page's terminal", async function () {
    if (vscode.env.uiKind === vscode.UIKind.Web) this.skip();

    const features = (await extensionUnderTest().activate()) as FeatureContainer;
    const configuration = vscode.workspace.getConfiguration('greybel');

    await vscode.commands.executeCommand('workbench.action.closeAllEditors');
    await configuration.update('interpreter.environmentType', 'In-Game', vscode.ConfigurationTarget.Workspace);
    await configuration.update('interpreter.port', await UnusedPort.find(), vscode.ConfigurationTarget.Workspace);

    const recorder = new DebugRecorder();

    try {
      await recorder.start(fixture('late-preview.src'), false);
      await recorder.awaitEnd();
    } finally {
      recorder.dispose();
      await configuration.update('interpreter.environmentType', undefined, vscode.ConfigurationTarget.Workspace);
      await configuration.update('interpreter.port', undefined, vscode.ConfigurationTarget.Workspace);
    }

    const job = features.jobs.records[0]!;
    const source = features.preview.sources.find((candidate) => candidate.id === job.outputSource);

    assert.ok(
      job.details.some((detail) => detail.value.startsWith('Grey Hack')),
      JSON.stringify(job.details)
    );
    assert.ok(source);
    assert.strictEqual(source.terminalSize, undefined);
    assert.strictEqual(job.output?.terminalSize, undefined);
    await vscode.commands.executeCommand('greybel.preview');
  });

  it('should show the scene and image of a run to a preview opened after it, centered and collapsed as the user left it', async () => {
    const features = (await extensionUnderTest().activate()) as FeatureContainer;

    await vscode.commands.executeCommand('workbench.action.closeAllEditors');

    const recorder = new DebugRecorder();

    try {
      await recorder.start(fixture('late-preview.src'), false);
      await recorder.awaitEnd();
    } finally {
      recorder.dispose();
    }

    await vscode.commands.executeCommand('greybel.preview', features.jobs.records[0]!.outputSource);

    const awaitFrame = async (matches: (frame: FrameDescription) => boolean): Promise<FrameDescription> => {
      let frame: FrameDescription | undefined;

      for (let attempt = 0; attempt < 400; attempt++) {
        frame = await features.preview.readFrame();
        if (matches(frame)) return frame;
        await new Promise((resolve) => setTimeout(resolve, 50));
      }

      assert.fail(`the preview shows no expected frame: ${frame?.text}`);
    };

    const frame = await awaitFrame((candidate) => candidate.placements.length > 0);

    assert.ok(frame.text.includes('after the clear'), frame.text);
    assert.ok(!frame.text.includes('available'), frame.text);

    const placement = frame.placements[0]!;

    assert.deepStrictEqual([placement.width, placement.height, placement.scale], [2, 1, 4]);
    assert.deepStrictEqual(Array.from(placement.rgba.subarray(0, 4)), [208, 48, 48, 255]);
    assert.strictEqual(frame.region?.height, 4);

    const terminalSize = features.preview.getTerminalSize();

    assert.ok(terminalSize !== undefined);
    assert.deepStrictEqual(
      [frame.region.x, frame.region.y],
      [
        Math.floor((terminalSize.width - 1000) / 2),
        terminalSize.height >= 600 ? Math.floor((terminalSize.height - 600) / 2) : terminalSize.height - 600
      ]
    );

    await vscode.commands.executeCommand('workbench.action.closeAllEditors');
    features.preview.setRegionCollapse(true);

    try {
      await vscode.commands.executeCommand('greybel.preview');

      const frameAfterCollapse = await awaitFrame(
        (candidate) => candidate.placements.length > 0 && candidate.region?.height === 0
      );

      assert.strictEqual(frameAfterCollapse.region!.textY - frameAfterCollapse.region!.y, 16);
    } finally {
      features.preview.setRegionCollapse(false);
      await vscode.commands.executeCommand('workbench.action.closeAllEditors');
      await vscode.commands.executeCommand('greybel.preview');
    }
  });

  it("should save the screen of a run that hasn't ended to its job record", async () => {
    const features = (await extensionUnderTest().activate()) as FeatureContainer;
    const recorder = new DebugRecorder();

    try {
      await recorder.start(fixture('unfinished-run.src'), false);

      const job = features.jobs.records[0]!;

      await waitFor(
        'the saved screen',
        () => Promise.resolve(job.output?.state !== undefined),
        () => JSON.stringify(job.output?.data.length)
      );

      assert.strictEqual(job.outcome, undefined);

      const texts = PreviewSource.readOutput(job.output!.state!).map((entry) =>
        entry instanceof Output.Print ? entry.text : ''
      );

      assert.ok(
        texts.some((text) => text.startsWith('\u001b]gb;')),
        texts.join('\n')
      );
      assert.ok(
        texts.some((text) => text.includes('after the clear')),
        texts.join('\n')
      );
      assert.ok(!texts.some((text) => text.includes('available')), texts.join('\n'));
    } finally {
      await vscode.debug.stopDebugging(recorder.session());
      await recorder.awaitEnd();
      recorder.dispose();
    }
  });
});
