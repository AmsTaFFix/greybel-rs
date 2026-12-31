import * as assert from 'assert';
import { renameSync, rmSync, writeFileSync } from 'fs';
import { join } from 'path';
import * as vscode from 'vscode';

import { ToolchainVersion } from '../../src/daemon/toolchain/version';
import type { FeatureContainer } from '../../src/feature-container';
import { DebugRecorder, PROGRAM } from './support/debug';
import { UnusedPort } from './support/port';
import { RUNS_WEB_ASSEMBLY } from './support/programs';
import { ErrorMessageStub } from './support/setup';
import { extensionUnderTest } from './support/webview';
import { TIMEOUT, fixture, openFixture, waitFor } from './support/workspace';

/** Below the 20 s a channel waits for its acknowledgement. */
const STARTUP_LIMIT_MS = 10_000;

async function replaceProgram(
  program: string,
  createScript: (original: string) => string,
  run: () => Promise<void>
): Promise<void> {
  const path = join(process.env.GREYBEL_TOOLCHAINS ?? '', ...ToolchainVersion.VERSION.split('/'), program);
  const original = `${path}.original`;

  renameSync(path, original);

  try {
    writeFileSync(path, createScript(original), { mode: 0o755 });
    await run();
  } finally {
    rmSync(path, { force: true });
    renameSync(original, path);
  }
}

describe('a program that ends while it starts', function () {
  this.timeout(TIMEOUT);

  before(async function () {
    if (process.platform === 'win32' || RUNS_WEB_ASSEMBLY) this.skip();

    await vscode.workspace
      .getConfiguration('greybel')
      .update('interpreter.useDefaultArgs', true, vscode.ConfigurationTarget.Workspace);
  });

  after(async () => {
    await vscode.workspace
      .getConfiguration('greybel')
      .update('interpreter.useDefaultArgs', undefined, vscode.ConfigurationTarget.Workspace);
  });

  it("should fail a run with the runtime's error at once", async () => {
    const address = `127.0.0.1:${await UnusedPort.find()}`;
    const recorder = new DebugRecorder();

    try {
      await replaceProgram(
        'greybel-runtime',
        (original) => `#!/bin/sh\nexec "${original}" --world ${address}\n`,
        async () => {
          const start = Date.now();

          await recorder.start(fixture(PROGRAM), false);
          await recorder.awaitEnd();

          const duration = Date.now() - start;
          const features = (await extensionUnderTest().activate()) as FeatureContainer;
          const endDetail = features.jobs.records[0]?.details.find((detail) => detail.label === 'Ended')?.value ?? '';

          assert.ok(
            endDetail.startsWith(
              `Failed to start: greybel-runtime exited with code 1: error: the world server at ${address} is unreachable`
            ),
            endDetail
          );
          assert.ok(duration < STARTUP_LIMIT_MS, `the run ended after ${duration} ms`);
        }
      );
    } finally {
      recorder.dispose();
    }
  });

  it("should fail a builder request with the builder's error at once", async () => {
    await replaceProgram(
      'greybel-builder',
      () => '#!/bin/sh\necho "the builder test failure" >&2\nexit 3\n',
      async () => {
        await openFixture(PROGRAM);

        const messages = new ErrorMessageStub();
        const start = Date.now();

        try {
          await vscode.commands.executeCommand('greybel.transform.clipboard');
          await waitFor('the failure of the request', () => messages.errors.length > 0);
        } finally {
          messages.restore();
        }

        const duration = Date.now() - start;

        assert.deepStrictEqual(messages.errors, ['greybel-builder exited with code 3: the builder test failure']);
        assert.ok(duration < STARTUP_LIMIT_MS, `the request ended after ${duration} ms`);
      }
    );
  });
});
