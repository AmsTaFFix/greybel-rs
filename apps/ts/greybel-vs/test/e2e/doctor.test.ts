import * as assert from 'assert';
import { join } from 'path';
import * as vscode from 'vscode';

import { ToolchainVersion } from '../../src/daemon/toolchain/version';
import { CheckId } from '../../src/doctor/doctor.generated';
import type { FeatureContainer } from '../../src/feature-container';
import { UnusedPort } from './support/port';
import { RUNS_WEB_ASSEMBLY } from './support/programs';
import { FakeGame } from './support/setup';
import { extensionUnderTest } from './support/webview';
import './support/world-settings';
import { TIMEOUT } from './support/workspace';

describe("the Overview's Health pane", function () {
  this.timeout(TIMEOUT);

  it("should show the checks of the daemon's doctor and apply the fix of one", async function () {
    if (vscode.env.uiKind === vscode.UIKind.Web || RUNS_WEB_ASSEMBLY) this.skip();

    const config = 'BepInEx/config/GreyHackMessageHook.cfg';
    const game = new FakeGame(['BepInEx/core/BepInEx.dll', 'BepInEx/plugins/GreyHackMessageHook5.dll', config]);
    const features = (await extensionUnderTest().activate()) as FeatureContainer;
    const findCheck = (id: string) => features.overview.state.doctor?.checks?.find((check) => check.id === id);

    await vscode.workspace.fs.writeFile(
      vscode.Uri.file(game.path(config)),
      Buffer.from(`[General]\n\nPort = ${await UnusedPort.find()}\nFeatures = \n`)
    );

    try {
      await features.overview.refreshHealth();

      assert.strictEqual(findCheck('hook')?.state, 'ok', JSON.stringify(features.overview.state.doctor));
      assert.deepStrictEqual(
        { state: findCheck('features')?.state, fix: findCheck('features')?.fix },
        { state: 'warning', fix: 'set-features' }
      );
      assert.strictEqual(findCheck('release'), undefined);
      assert.deepStrictEqual(
        { state: findCheck('toolchain')?.state, fix: findCheck('toolchain')?.fix },
        { state: 'ok', fix: null }
      );
      assert.ok(
        findCheck('toolchain')?.detail.includes(join(...ToolchainVersion.VERSION.split('/'))),
        findCheck('toolchain')?.detail
      );
      assert.deepStrictEqual(
        {
          state: findCheck('data-folder')?.state,
          area: findCheck('data-folder')?.area,
          description: findCheck('data-folder')?.description,
          hasWorldsVariable: findCheck('data-folder')?.detail.includes('(GREYBEL_WORLDS)')
        },
        {
          state: 'ok',
          area: 'data-folder',
          description: CheckId.members.find(({ name }) => name === 'DataFolder')?.docs,
          hasWorldsVariable: true
        }
      );

      const isFixSuccessful = await features.overview.applyFix('set-features');

      assert.ok(isFixSuccessful, features.overview.state.doctor?.failure ?? undefined);
      assert.strictEqual(findCheck('features')?.state, 'ok');
      assert.ok(
        new TextDecoder()
          .decode(await vscode.workspace.fs.readFile(vscode.Uri.file(game.path(config))))
          .includes('Features = terminal-extension')
      );
    } finally {
      game.remove();
    }
  });

  it("should name what the section needs where the native programs can't run", async function () {
    if (!RUNS_WEB_ASSEMBLY) this.skip();

    const features = (await extensionUnderTest().activate()) as FeatureContainer;
    const { doctor, doctorUnavailability, canInstallNativePrograms } = features.overview.state;

    assert.strictEqual(doctor, null);
    assert.strictEqual(canInstallNativePrograms, false);
    assert.ok(
      /^Greybel's checks need the native programs, which can't run on this system \(.+\)\.$/.test(
        doctorUnavailability ?? ''
      ),
      doctorUnavailability ?? undefined
    );
  });
});
