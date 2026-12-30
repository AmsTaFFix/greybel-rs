import { beforeAll, describe, expect, it } from 'vitest';

import { DaemonConnection, DaemonFailure, DaemonHost, UpdateRefusal } from '../src/index.js';
import { BUILD_TIMEOUT, TOOLCHAIN_VERSION, buildExamples, escapeRegExp, shutdown } from './support/daemon.js';
import { OlderDaemon } from './support/older-daemon.js';

beforeAll(buildExamples, BUILD_TIMEOUT);

describe('a daemon with an older duplex core', () => {
  it('should be reported with its version', async () => {
    const { access } = await OlderDaemon.start();
    const failures = await Promise.all(
      [DaemonConnection.open(access), DaemonHost.open(access)].map((connection) =>
        connection.catch((error: unknown) => error)
      )
    );

    for (const failure of failures) {
      expect(failure).toBeInstanceOf(DaemonFailure);
      expect((failure as DaemonFailure).incompatibility?.isDaemonOlder).toBe(true);
      expect((failure as DaemonFailure).message).toMatch(
        new RegExp(`^The Greybel daemon on port ${access.port} \\(greybel ${escapeRegExp(OlderDaemon.VERSION)}\\): `)
      );
    }
  });

  it('should update when no tasks run', async () => {
    const daemon = await OlderDaemon.start();
    const result = await daemon.update(TOOLCHAIN_VERSION);

    await shutdown(daemon.access);

    expect([result.version, result.isReplacement]).toEqual([TOOLCHAIN_VERSION, true]);
    expect(result.pid).not.toBe(daemon.process.pid);
  }, 60_000);

  it('should name its running tasks and stop them only with force', async () => {
    const daemon = await OlderDaemon.start();

    daemon.addTask();

    const refusal = await daemon.findRefusal();
    const { exitCode, signalCode } = daemon.process;
    const result = await daemon.update(TOOLCHAIN_VERSION, true);

    await shutdown(daemon.access);

    expect(refusal).toBeInstanceOf(UpdateRefusal);
    expect((refusal as UpdateRefusal).message).toBe(
      `The Greybel daemon on port ${daemon.access.port} requires an update but has running tasks: 2 (greybel run).`
    );
    expect((refusal as UpdateRefusal).tasks?.map((task) => [task.id, task.title])).toEqual([[2n, 'greybel run']]);
    expect([exitCode, signalCode]).toEqual([null, null]);
    expect(result.isReplacement).toBe(true);
  }, 60_000);

  it('should report why its programs refuse an update', async () => {
    const daemon = await OlderDaemon.start();
    const refusal = await daemon.findRefusal('9.9.9');

    expect(refusal).toBeInstanceOf(UpdateRefusal);
    expect((refusal as UpdateRefusal).tasks).toBeUndefined();
    expect((refusal as UpdateRefusal).message).toContain('NotFound');
  });

  it('should name its process when its programs are missing', async () => {
    const daemon = await OlderDaemon.start();

    daemon.removePrograms();

    const refusal = await daemon.findRefusal();

    expect(refusal).toBeInstanceOf(UpdateRefusal);
    expect((refusal as UpdateRefusal).message).toBe(
      `The Greybel daemon on port ${daemon.access.port} couldn't be updated: ` +
        `${daemon.toolchain.resolveProgramPath('greybel')} is missing; end process ${daemon.process.pid} to stop the daemon`
    );
  });

  it('should update automatically when a connection allows it', async () => {
    const daemon = await OlderDaemon.start();
    const connection = await DaemonConnection.openOrStart(
      daemon.access,
      daemon.createCommand().withAutomaticUpdate(TOOLCHAIN_VERSION)
    );

    connection.close();
    await shutdown(daemon.access);

    expect(connection.info.version).toBe(TOOLCHAIN_VERSION);
  }, 60_000);

  it('should keep running when a connection does not allow an update', async () => {
    const daemon = await OlderDaemon.start();
    const failure = await DaemonConnection.openOrStart(daemon.access, daemon.createCommand()).catch(
      (error: unknown) => error
    );

    expect((failure as DaemonFailure).incompatibility?.isDaemonOlder).toBe(true);
    expect([daemon.process.exitCode, daemon.process.signalCode]).toEqual([null, null]);
  });
});
