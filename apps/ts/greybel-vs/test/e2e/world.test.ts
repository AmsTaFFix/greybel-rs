import * as assert from 'assert';
import * as vscode from 'vscode';

import { WorldSize } from '../../src/overview/webview/panes/simulator/world-size';
import type { FeatureContainer } from '../../src/feature-container';
import './support/world-settings';
import { extensionUnderTest } from './support/webview';
import { WRITE, readContent, run } from './support/world';
import { TIMEOUT } from './support/workspace';

describe('the mock world the debug sessions share', function () {
  this.timeout(TIMEOUT);

  before(async () => {
    await vscode.workspace
      .getConfiguration('greybel')
      .update('interpreter.useDefaultArgs', true, vscode.ConfigurationTarget.Workspace);
    await vscode.commands.executeCommand('greybel.resetWorld');
  });

  after(async () => {
    await vscode.workspace
      .getConfiguration('greybel')
      .update('interpreter.useDefaultArgs', undefined, vscode.ConfigurationTarget.Workspace);
  });

  it("should let a session's program read what another session's program wrote", async () => {
    await run(WRITE);

    assert.strictEqual(await readContent(), '"from the writer"');
  });

  it('should start a new world once it is reset', async () => {
    await run(WRITE);
    await vscode.commands.executeCommand('greybel.resetWorld');

    assert.strictEqual(await readContent(), 'null');
  });

  it('should list and delete saved worlds on desktop and omit them on web', async () => {
    await run(WRITE);

    const features = (await extensionUnderTest().activate()) as FeatureContainer;

    await features.overview.refreshWorlds();

    const { world, worldEntries } = features.overview.state;

    assert.ok(world);
    if (world.kind === 'memory' || vscode.env.uiKind === vscode.UIKind.Web) {
      assert.strictEqual(world.kind, 'memory');
      assert.strictEqual(worldEntries, null);

      return;
    }

    assert.strictEqual(world.kind, 'shared');
    assert.ok(worldEntries);

    const entry = worldEntries.find((candidate) => candidate.seed === world.seed);

    assert.ok(entry);
    assert.ok(Number(entry.size) > 0);
    assert.strictEqual(entry.isRunning, true);

    await features.overview.deleteWorld(entry.seed, entry.isRunning);
    await features.overview.refreshWorlds();

    assert.ok(!features.overview.state.worldEntries?.some((candidate) => candidate.seed === entry.seed));
  });
});

describe('world size text', () => {
  it('should use binary units and one decimal where useful', () => {
    const cases = [
      ['1023', '1023 B'],
      ['1024', '1 KB'],
      ['1536', '1.5 KB'],
      ['1572864', '1.5 MB'],
      ['86220', '84.2 KB'],
      ['6608701', '6.3 MB'],
      ['1288490189', '1.2 GB']
    ] as const;

    for (const [bytes, text] of cases) assert.strictEqual(new WorldSize(bytes).format(), text);
  });
});
