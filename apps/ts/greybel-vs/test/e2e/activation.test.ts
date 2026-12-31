import * as assert from 'assert';
import { existsSync } from 'fs';
import { join } from 'path';
import * as vscode from 'vscode';
import { DaemonAccess, DaemonConnection, DaemonHost } from 'greybel-daemon-client';

import { NativeToolchain } from '../../src/daemon/native-toolchain';
import { ExtensionToolchain } from '../../src/daemon/toolchain/installation';
import { ToolchainVersion } from '../../src/daemon/toolchain/version';
import { ENTRY, OUTPUT, waitForFiles } from './support/build';
import { RUNS_WEB_ASSEMBLY } from './support/programs';
import { extensionUnderTest } from './support/webview';
import { TIMEOUT, fixture, openFixture, waitFor } from './support/workspace';

describe('activation', function () {
  this.timeout(TIMEOUT);

  after(async () => {
    await vscode.workspace.fs.delete(fixture(OUTPUT), { recursive: true }).then(undefined, () => undefined);
  });

  it('should start the daemon on activation with native programs', async () => {
    const extension = extensionUnderTest();
    const access = DaemonAccess.createForPort(vscode.workspace.getConfiguration('greybel').get<number>('daemon.port')!);

    assert.strictEqual(extension.isActive, false, 'this test runs first, before another test activates the extension');

    // The fixed test daemon folder can contain an earlier run's daemon.
    const host = await DaemonHost.open(access).catch(() => undefined);

    host?.shutdown();
    await host?.channel.closeEvent;
    host?.close();

    await extension.activate();
    await openFixture(ENTRY);

    if (RUNS_WEB_ASSEMBLY) {
      assert.strictEqual(await access.canConnect(), false, 'a daemon runs on the WebAssembly programs');
      await vscode.commands.executeCommand('greybel.buildFileFromContext', fixture(ENTRY));
      await waitForFiles(fixture(OUTPUT), 3);
      assert.strictEqual(await access.canConnect(), false, 'a daemon runs after a WebAssembly build');

      return;
    }

    await waitFor('the daemon to run after activation', () => access.canConnect());

    const connection = await DaemonConnection.open(access);
    const { toolchain } = new ExtensionToolchain().createNativeToolchain();

    connection.close();
    assert.strictEqual(connection.info.programPath, toolchain.resolveProgramPath('greybel-daemon'));
    assert.ok(!existsSync(join(toolchain.store.folder, '.bootstrap')));
  });

  it("should run every development program from the store's folder of its branch", async () => {
    const extensionToolchain = new ExtensionToolchain();
    const nativeToolchain = extensionToolchain.createNativeToolchain();
    const { toolchain } = nativeToolchain;

    assert.ok(ToolchainVersion.isDevelopment(), ToolchainVersion.VERSION);
    assert.strictEqual(
      toolchain.folder,
      join(extensionToolchain.store.folder, 'dev', ToolchainVersion.VERSION.slice('dev/'.length))
    );
    assert.deepStrictEqual(nativeToolchain.request.requirement, undefined);
    assert.ok(await toolchain.hasPrograms(NativeToolchain.EXTENSION_PROGRAMS));

    // The WebAssembly run's store contains non-executable placeholders.
    const probe = toolchain.probe();

    if (RUNS_WEB_ASSEMBLY) await assert.rejects(probe);
    else await probe;
  });
});
