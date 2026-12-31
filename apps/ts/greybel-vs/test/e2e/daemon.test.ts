import * as assert from 'assert';
import { execFile } from 'child_process';
import { chmodSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'fs';
import { tmpdir } from 'os';
import { join } from 'path';
import * as vscode from 'vscode';
import {
  ClientToolchain,
  DaemonAccess,
  DaemonConnection,
  DescribeTask,
  ListTasks,
  Program,
  TaskKind,
  ToolchainStore
} from 'greybel-daemon-client';

import { NativeDaemon } from '../../src/daemon/native';
import type { FeatureContainer } from '../../src/feature-container';
import { NativeToolchain } from '../../src/daemon/native-toolchain';
import { ExtensionToolchain } from '../../src/daemon/toolchain/installation';
import { ToolchainVersion } from '../../src/daemon/toolchain/version';
import { DoctorClient } from '../../src/doctor/client';
import { DaemonUpdate } from '../../src/doctor/daemon-update';
import { DoctorTool } from '../../src/doctor/tool';
import { DoctorMonitor } from '../../src/overview/host/monitors/doctor-monitor';
import { Overview } from '../../src/overview/host/overview-view';
import { StatusReportText } from '../../src/setup/report-text';
import { ENTRY, OUTPUT, waitForFiles } from './support/build';
import { DebugRecorder, LOOP, PROGRAM } from './support/debug';
import { UnusedPort } from './support/port';
import { RUNS_WEB_ASSEMBLY } from './support/programs';
import { FakeGame, SessionRecorder } from './support/setup';
import { extensionUnderTest } from './support/webview';
import { TIMEOUT, fixture, waitFor } from './support/workspace';

describe("the machine's daemon", function () {
  this.timeout(TIMEOUT);

  after(async () => {
    await vscode.workspace.fs.delete(fixture(OUTPUT), { recursive: true }).then(undefined, () => undefined);
  });

  it('should run builds as its tasks', async function () {
    if (RUNS_WEB_ASSEMBLY) this.skip();

    await vscode.commands.executeCommand('greybel.buildFileFromContext', fixture(ENTRY));
    await waitForFiles(fixture(OUTPUT), 3);

    const port = vscode.workspace.getConfiguration('greybel').get<number>('daemon.port')!;
    const connection = await DaemonConnection.open(DaemonAccess.createForPort(port));

    try {
      const tasks = await connection.channel.send(new ListTasks());
      const builds = tasks.filter((task) => task.kind === TaskKind.Build);

      assert.ok(builds.length > 0, JSON.stringify(tasks.map((task) => task.title)));

      const build = await connection.channel.send(new DescribeTask({ task: builds[0]!.id }));

      assert.deepStrictEqual([build.program, build.arguments], [Program.Builder, []]);
    } finally {
      connection.close();
    }
  });

  it("should run the setup page's doctor as its task", async function () {
    if (RUNS_WEB_ASSEMBLY) this.skip();

    const game = new FakeGame(['BepInEx/core/BepInEx.dll']);
    const recorder = new SessionRecorder();
    const port = vscode.workspace.getConfiguration('greybel').get<number>('daemon.port')!;

    try {
      await recorder.session.receive({ type: 'ready' });

      assert.strictEqual(recorder.report?.status.folder, game.folder);

      const connection = await DaemonConnection.open(DaemonAccess.createForPort(port));

      try {
        const tasks = await connection.channel.send(new ListTasks());
        const doctor = tasks.find((task) => task.kind === TaskKind.Doctor);

        assert.strictEqual(doctor?.program, Program.Doctor, JSON.stringify(tasks.map((task) => task.title)));
      } finally {
        connection.close();
      }
    } finally {
      game.remove();
    }
  });

  it('should title runtime tasks with the job title', async function () {
    if (RUNS_WEB_ASSEMBLY) this.skip();

    const config = vscode.workspace.getConfiguration('greybel');
    const recorder = new DebugRecorder();

    await config.update('interpreter.useDefaultArgs', true, vscode.ConfigurationTarget.Workspace);

    try {
      await recorder.start(fixture(PROGRAM), false);
      await recorder.awaitEnd();

      const port = config.get<number>('daemon.port')!;
      const connection = await DaemonConnection.open(DaemonAccess.createForPort(port));

      try {
        const tasks = await connection.channel.send(new ListTasks());

        assert.ok(
          tasks.some((task) => task.title === `Running ${PROGRAM}`),
          JSON.stringify(tasks.map((task) => task.title))
        );
      } finally {
        connection.close();
      }
    } finally {
      recorder.dispose();
      await config.update('interpreter.useDefaultArgs', undefined, vscode.ConfigurationTarget.Workspace);
    }
  });
});

describe("a daemon that doesn't respond", function () {
  this.timeout(TIMEOUT * 2);

  const folder = mkdtempSync(join(tmpdir(), 'greybel-vs-unresponsive-daemon-'));
  const toolchain = new ClientToolchain(new ToolchainStore(join(folder, 'toolchains')), ToolchainVersion.VERSION);
  const program = toolchain.resolveProgramPath('greybel-daemon');
  const pidFile = join(folder, 'pids');
  const readPids = () => (existsSync(pidFile) ? readFileSync(pidFile, 'utf8').trim().split('\n') : []);
  const isRunning = (pid: string) => {
    try {
      process.kill(Number(pid), 0);

      return true;
    } catch {
      return false;
    }
  };

  after(() => {
    readPids()
      .filter(isRunning)
      .forEach((pid) => process.kill(Number(pid), 'SIGKILL'));
    rmSync(folder, { recursive: true, force: true });
  });

  it('should be started once for concurrent requests, killed on timeout and not started again by itself', async function () {
    if (process.platform === 'win32' || RUNS_WEB_ASSEMBLY) this.skip();

    const daemonProgram = ToolchainStore.createForCurrentUser().resolveProgramPath(
      ToolchainVersion.VERSION,
      'greybel-daemon'
    );

    mkdirSync(toolchain.folder, { recursive: true });
    // `GREYBEL_TEST_DAEMON_BLOCK` makes the spawned daemon block before it listens.
    writeFileSync(program, `#!/bin/sh\necho $$ >> "${pidFile}"\nexec "${daemonProgram}" "$@"\n`);
    chmodSync(program, 0o755);

    const access = new DaemonAccess(await UnusedPort.find(), join(folder, 'daemon.token'));
    const daemon = new NativeDaemon(new NativeToolchain(toolchain), undefined, () => access);
    const health = new DoctorMonitor(
      new DoctorTool(
        new DoctorClient(daemon.dispatcher),
        new DaemonUpdate(
          () => access,
          () => Promise.resolve(false),
          daemon.link
        ),
        folder
      )
    );

    try {
      process.env.GREYBEL_TEST_DAEMON_BLOCK = 'start';

      try {
        await Promise.all([
          daemon.link.open().catch(() => undefined),
          health.refresh(),
          daemon.worldStorage.list().catch(() => undefined)
        ]);
      } finally {
        delete process.env.GREYBEL_TEST_DAEMON_BLOCK;
      }

      const pids = readPids();
      const daemonPid = /^pid (\d+)$/m.exec(readFileSync(join(folder, 'daemon.run.lock'), 'utf8'))?.[1];
      const failure = `the daemon couldn't start: ${daemonProgram} didn't respond within 30 s and was stopped; see `;

      assert.strictEqual(pids.length, 1, pids.join(', '));
      assert.strictEqual(isRunning(daemonPid!), false, `the daemon ${daemonPid} runs`);
      assert.ok(health.state.failure?.startsWith(failure), health.state.failure ?? undefined);
      assert.ok(
        daemon.link.state.kind === 'failed' && daemon.link.state.reason.startsWith(failure),
        JSON.stringify(daemon.link.state)
      );

      await new Promise((resolve) => setTimeout(resolve, 2000));

      assert.deepStrictEqual(readPids(), pids);
    } finally {
      health.dispose();
      daemon.dispose();
    }
  });
});

describe("the window's daemon connection", function () {
  this.timeout(TIMEOUT * 2);

  const getConfig = () => vscode.workspace.getConfiguration('greybel');
  const openDaemon = () => DaemonConnection.open(DaemonAccess.createForPort(getConfig().get<number>('daemon.port')!));
  const listTasks = async () => {
    const connection = await openDaemon();

    try {
      return { pid: connection.info.pid, tasks: await connection.channel.send(new ListTasks()) };
    } finally {
      connection.close();
    }
  };

  const describeOverview = (features: FeatureContainer) => JSON.stringify(features.overview.state);
  let game: FakeGame | undefined;

  before(async function () {
    if (RUNS_WEB_ASSEMBLY) this.skip();

    game = new FakeGame(['BepInEx/core/BepInEx.dll']);
    await getConfig().update('createIngame.port', await UnusedPort.find(), vscode.ConfigurationTarget.Workspace);
    await extensionUnderTest().activate();
    await vscode.commands.executeCommand(`${Overview.VIEW}.focus`);
  });

  after(async () => {
    game?.remove();
    await getConfig().update('createIngame.port', undefined, vscode.ConfigurationTarget.Workspace);
  });

  it('should show the game and the checks in the Overview without a refresh', async function () {
    const features = (await extensionUnderTest().activate()) as FeatureContainer;

    await waitFor(
      'the Overview to show the game, its session and the checks',
      () => {
        const { daemon, game: gameState, doctor } = features.overview.state;
        const installText = gameState?.installText ?? null;

        return (
          daemon?.kind === 'running' &&
          installText !== null &&
          StatusReportText.read(installText).status.folder === game!.folder &&
          gameState?.sessionFailure !== null &&
          (doctor?.checks?.length ?? 0) > 0
        );
      },
      () => describeOverview(features)
    );
  });

  it('should reconnect after the daemon is killed and refresh the Overview', async function () {
    const features = (await extensionUnderTest().activate()) as FeatureContainer;
    const { pid } = await listTasks();
    let currentProcess: Awaited<ReturnType<typeof listTasks>> | undefined;

    process.kill(pid, 'SIGKILL');
    await waitFor(
      "the new daemon to run the Overview's game watch and doctor",
      async () => {
        currentProcess = await listTasks().catch(() => undefined);

        return (
          currentProcess !== undefined &&
          currentProcess.pid !== pid &&
          currentProcess.tasks.some((task) => task.kind === TaskKind.GameWatch && task.end === undefined) &&
          currentProcess.tasks.some((task) => task.kind === TaskKind.Doctor)
        );
      },
      () => JSON.stringify(currentProcess?.tasks.map((task) => task.title))
    );
    await waitFor(
      'the Overview to show the running daemon and its checks',
      () => {
        const { daemon, game: gameState, doctor } = features.overview.state;

        return (
          daemon?.kind === 'running' &&
          gameState?.isCheckActive === false &&
          gameState.installText !== null &&
          doctor?.isCheckActive === false &&
          doctor.failure === null &&
          (doctor.checks?.length ?? 0) > 0
        );
      },
      () => describeOverview(features)
    );
  });

  it('should start the installed daemon after a development toolchain is installed', async function () {
    if (process.platform === 'win32') this.skip();

    const features = (await extensionUnderTest().activate()) as FeatureContainer;
    const { toolchain } = new ExtensionToolchain().createNativeToolchain();
    const programs = mkdtempSync(join(tmpdir(), 'greybel-vs-programs-'));
    const { pid } = await listTasks();
    let currentProcess: Awaited<ReturnType<typeof listTasks>> | undefined;

    try {
      cpSync(toolchain.folder, programs, { recursive: true });

      const output = await new Promise<string>((resolve, reject) =>
        execFile(
          join(programs, 'greybel-daemon'),
          ['toolchain', 'install', '--from', programs],
          (error, stdout, stderr) => (error === null ? resolve(stdout) : reject(new Error(`${error.message}${stderr}`)))
        )
      );

      assert.ok(output.includes(`Stopped the daemon on port ${getConfig().get<number>('daemon.port')}`), output);
      await waitFor(
        "the installed daemon to run the Overview's game watch",
        async () => {
          currentProcess = await listTasks().catch(() => undefined);

          return (
            currentProcess !== undefined &&
            currentProcess.pid !== pid &&
            currentProcess.tasks.some((task) => task.kind === TaskKind.GameWatch && task.end === undefined)
          );
        },
        () => JSON.stringify(currentProcess?.tasks.map((task) => task.title))
      );
      assert.strictEqual(features.overview.state.daemon?.kind, 'running');
    } finally {
      rmSync(programs, { recursive: true, force: true });
    }
  });

  it('should run a build while a run is active', async function () {
    const recorder = new DebugRecorder();

    await getConfig().update('interpreter.useDefaultArgs', true, vscode.ConfigurationTarget.Workspace);
    await vscode.workspace.fs.delete(fixture(OUTPUT), { recursive: true }).then(undefined, () => undefined);

    try {
      await recorder.start(fixture(LOOP), false);
      await waitFor('the run to be a running task of the daemon', async () =>
        (await listTasks()).tasks.some((task) => task.title === `Running ${LOOP}` && task.end === undefined)
      );
      await vscode.commands.executeCommand('greybel.buildFileFromContext', fixture(ENTRY));
      await waitForFiles(fixture(OUTPUT), 3);

      const { tasks } = await listTasks();

      assert.ok(
        tasks.some((task) => task.title === `Running ${LOOP}` && task.end === undefined),
        JSON.stringify(tasks.map((task) => task.title))
      );

      await vscode.debug.stopDebugging(recorder.session());
      await recorder.awaitEnd();
    } finally {
      recorder.dispose();
      await getConfig().update('interpreter.useDefaultArgs', undefined, vscode.ConfigurationTarget.Workspace);
    }
  });
});
