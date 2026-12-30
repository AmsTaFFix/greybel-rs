import { spawnSync } from 'node:child_process';
import process from 'node:process';

import { describe, expect, it } from 'vitest';

import { DaemonRun } from '../src/daemon-run.js';
import { RunLock } from './support/run-lock.js';

describe('the run of the daemon', () => {
  it("should read the daemon's process and toolchain from its run lock", async () => {
    const run = await DaemonRun.find(RunLock.createAccess(RunLock.describe(process.pid)));

    expect([run?.pid, run?.toolchain, run?.toolchainFolder]).toEqual([process.pid, '1.0.3', '/my store/toolchains']);
  });

  it('should find no daemon without a run lock', async () => {
    expect(await DaemonRun.find(RunLock.createAccess())).toBeUndefined();
  });

  it('should find no daemon when its process ended without removing the run lock', async () => {
    const { pid } = spawnSync(process.execPath, ['--version']);

    expect(await DaemonRun.find(RunLock.createAccess(RunLock.describe(pid)))).toBeUndefined();
  });

  it.each(['', 'pid 0\ntoolchain 1.0.3\n', 'pid x\ntoolchain 1.0.3\n', `pid ${process.pid}\n`])(
    'should find no daemon in the incomplete run lock %j',
    async (runLock) => {
      expect(await DaemonRun.find(RunLock.createAccess(runLock))).toBeUndefined();
    }
  );

  it('should read a run lock without a toolchain folder', async () => {
    const run = await DaemonRun.find(RunLock.createAccess(`pid ${process.pid}\ntoolchain 1.0.3\n`));

    expect([run?.toolchain, run?.toolchainFolder]).toEqual(['1.0.3', undefined]);
  });

  it("should name the daemon's version only while it runs", async () => {
    expect([
      await DaemonRun.describeDaemon(RunLock.createAccess(RunLock.describe(process.pid))),
      await DaemonRun.describeDaemon(RunLock.createAccess())
    ]).toEqual([
      `The Greybel daemon on port ${RunLock.PORT} (greybel 1.0.3)`,
      `The Greybel daemon on port ${RunLock.PORT}`
    ]);
  });
});
