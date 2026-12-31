import { readFileSync, writeFileSync } from 'node:fs';
import { createServer, type Socket } from 'node:net';
import { dirname, join } from 'node:path';
import process from 'node:process';

import { beforeAll, describe, expect, it } from 'vitest';

import {
  DaemonAccess,
  DaemonConnection,
  DaemonFailure,
  DaemonHost,
  ListTasks,
  ServiceKey,
  StartService
} from '../src/index.js';
import {
  BUILD_TIMEOUT,
  SERVICE,
  buildExamples,
  createDaemonCommand,
  createUnusedPortAccess,
  escapeRegExp,
  shutdown
} from './support/daemon.js';

beforeAll(buildExamples, BUILD_TIMEOUT);

describe('the connection to the daemon', () => {
  it('should start the daemon when none runs and share a service', async () => {
    const access = await createUnusedPortAccess();
    const first = await DaemonConnection.openOrStart(access, createDaemonCommand());
    const second = await DaemonConnection.open(access);

    const key = new ServiceKey({ name: 'test', parameters: [] });

    try {
      const [one, other] = await Promise.all([
        first.channel.send(new StartService({ key, ...SERVICE })),
        second.channel.send(new StartService({ key, ...SERVICE }))
      ]);
      const tasks = await second.channel.send(new ListTasks());

      expect(one.task).toBe(other.task);
      expect(one.endpoint).toMatch(/^127\.0\.0\.1:\d+$/);
      expect(tasks.map((task) => task.service?.name)).toEqual(['test']);
    } finally {
      await shutdown(access);
      first.close();
      second.close();
    }
  });

  it('should report a port whose daemon has no token file of this user as used by another program', async () => {
    const access = await createUnusedPortAccess();
    const connection = await DaemonConnection.openOrStart(access, createDaemonCommand());
    const failure = await DaemonConnection.open(new DaemonAccess(access.port, `${access.tokenFile}.other`)).catch(
      (error: unknown) => error
    );

    await shutdown(access);
    connection.close();

    expect(failure).toBeInstanceOf(DaemonFailure);
    expect((failure as DaemonFailure).message).toContain(`port ${access.port} is used by another program`);
  });

  it('should describe the daemon over the daemon host and update it to its own version without a replacement', async () => {
    const access = await createUnusedPortAccess();
    const connection = await DaemonConnection.openOrStart(access, createDaemonCommand());
    const host = await DaemonHost.open(access);

    try {
      const result = await host.update('0.0.1', undefined, false);

      expect([host.description.version, host.description.pid, result.isReplacement]).toEqual([
        connection.info.version,
        connection.info.pid,
        false
      ]);
    } finally {
      host.close();
      connection.close();
      await shutdown(access);
    }
  });

  it('should report another program on the port instead of starting a daemon', async () => {
    const access = await createUnusedPortAccess();
    const sockets: Socket[] = [];
    const server = createServer((socket) => {
      sockets.push(socket);
      socket.on('error', () => {});
      socket.write(Buffer.alloc(64, 0xff));
    });

    await new Promise<void>((resolve) => server.listen(access.port, '127.0.0.1', resolve));
    writeFileSync(access.tokenFile, 'token');

    try {
      const failure = await DaemonConnection.openOrStart(access, createDaemonCommand()).catch(
        (error: unknown) => error
      );

      expect((failure as DaemonFailure).message).toBe(
        `port ${access.port} is used by another program or another user's Greybel daemon; choose another port with ` +
          '--daemon-port or GREYBEL_DAEMON_PORT, or with greybel.daemon.port in VS Code'
      );
    } finally {
      sockets.forEach((socket) => socket.destroy());
      await new Promise((resolve) => server.close(resolve));
    }
  });

  it('should start one daemon for connections that start it at once', async () => {
    const access = await createUnusedPortAccess();
    const spawnLog = join(dirname(access.tokenFile), 'spawns');

    process.env.GREYBEL_TEST_SPAWN_LOG = spawnLog;

    try {
      const connections = await Promise.all(
        Array.from({ length: 4 }, () => DaemonConnection.openOrStart(access, createDaemonCommand()))
      );

      try {
        expect([
          new Set(connections.map((connection) => connection.info.pid)).size,
          readFileSync(spawnLog, 'utf8').trim().split('\n').length
        ]).toEqual([1, 1]);
      } finally {
        connections.forEach((connection) => connection.close());
        await shutdown(access);
      }
    } finally {
      delete process.env.GREYBEL_TEST_SPAWN_LOG;
    }
  }, 60_000);

  it("should report a started daemon that doesn't respond in time and start the next one", async () => {
    const access = await createUnusedPortAccess();
    const command = createDaemonCommand();

    process.env.GREYBEL_TEST_DAEMON_BLOCK = 'start';

    const failure = await DaemonConnection.openOrStart(access, command)
      .catch((error: unknown) => error)
      .finally(() => delete process.env.GREYBEL_TEST_DAEMON_BLOCK);

    expect((failure as DaemonFailure).message).toMatch(
      new RegExp(
        `^the daemon couldn't start: ${escapeRegExp(command.program)} didn't respond within 30 s and was stopped; see `
      )
    );

    const connection = await DaemonConnection.openOrStart(access, command);

    connection.close();
    await shutdown(access);
  }, 90_000);

  it('should report that no daemon runs', async () => {
    const failure = await DaemonConnection.open(await createUnusedPortAccess()).catch((error: unknown) => error);

    expect(failure).toBeInstanceOf(DaemonFailure);
    expect((failure as DaemonFailure).isAbsent).toBe(true);
  });
});
