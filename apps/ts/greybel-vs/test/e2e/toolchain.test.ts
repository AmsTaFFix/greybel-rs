import * as assert from 'assert';
import { execFileSync } from 'child_process';
import { createHash } from 'crypto';
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync } from 'fs';
import { createServer, type Server } from 'http';
import { tmpdir } from 'os';
import { dirname, join } from 'path';
import * as vscode from 'vscode';
import {
  DaemonAccess,
  DaemonConnection,
  DaemonHost,
  Program,
  StartTask,
  TaskKind,
  ToolchainStore
} from 'greybel-daemon-client';
import { JsonWriter } from '@typeport/typecast-json';

import { ExtensionToolchain } from '../../src/daemon/toolchain/installation';
import { ToolchainPrompt } from '../../src/daemon/toolchain/prompt';
import { ReleaseFeed } from '../../src/daemon/toolchain/release-feed';
import { ReleaseAsset, ReleaseManifest } from '../../src/daemon/toolchain/greybel-release.generated';
import { ToolchainVersion } from '../../src/daemon/toolchain/version';
import { UnusedPort } from './support/port';
import { RUNS_WEB_ASSEMBLY } from './support/programs';
import { TIMEOUT, waitFor } from './support/workspace';

const RELEASE = '99.0.0';

describe('the toolchain', function () {
  this.timeout(TIMEOUT);

  const folder = mkdtempSync(join(tmpdir(), 'greybel-vs-toolchain-'));
  const sourceToolchain = new ExtensionToolchain().createNativeToolchain().toolchain;
  const createToolchain = (store: string, access: DaemonAccess) =>
    new ExtensionToolchain(new ToolchainStore(store), new ReleaseFeed(feedUrl, RELEASE), () => access, RELEASE);
  const resolveDaemonPath = (store: string) => new ToolchainStore(store).resolveProgramPath(RELEASE, 'greybel-daemon');
  let feed: Server;
  let feedUrl: string;
  let access: DaemonAccess;
  let archivePath: string;
  const requests: string[] = [];

  before(async function () {
    if (RUNS_WEB_ASSEMBLY) this.skip();

    const release = join(folder, 'release');
    const archiveName = `greybel-${RELEASE}-${ReleaseFeed.getTarget()}`;
    const files: Record<string, Buffer> = {};

    mkdirSync(join(release, archiveName), { recursive: true });

    for (const file of readdirSync(sourceToolchain.folder)) {
      copyFileSync(join(sourceToolchain.folder, file), join(release, archiveName, file));
    }

    archivePath = `/${RELEASE}/${archiveName}.tar.gz`;
    execFileSync('tar', ['-czf', join(release, `${archiveName}.tar.gz`), '-C', release, archiveName]);
    files[`/${RELEASE}/${archiveName}.tar.gz`] = readFileSync(join(release, `${archiveName}.tar.gz`));
    files[`/${RELEASE}/greybel-daemon`] = readFileSync(sourceToolchain.resolveProgramPath('greybel-daemon'));
    feed = await new Promise<Server>((resolve) => {
      const server = createServer((request, response) => {
        const content = files[request.url ?? ''];

        requests.push(request.url ?? '');

        response.writeHead(content === undefined ? 404 : 200).end(content);
      }).listen(0, '127.0.0.1', () => resolve(server));
    });

    const address = feed.address();

    feedUrl = `http://127.0.0.1:${typeof address === 'object' && address !== null ? address.port : 0}`;

    const asset = (path: string) =>
      new ReleaseAsset({
        url: `${feedUrl}${path}`,
        sha256: createHash('sha256').update(files[path]!).digest('hex'),
        size: files[path]!.length
      });
    const manifest = new ReleaseManifest({
      version: RELEASE,
      tag: `greybel/v${RELEASE}`,
      assets: { [ReleaseFeed.getTarget()]: asset(`/${RELEASE}/${archiveName}.tar.gz`) },
      daemons: { [ReleaseFeed.getTarget()]: asset(`/${RELEASE}/greybel-daemon`) }
    });
    const writer = new JsonWriter();

    manifest.writeJson(writer);
    files[`/${RELEASE}/release.json`] = Buffer.from(writer.getText());
    process.env.GREYBEL_TEST_RELEASE_FEED = feedUrl;
    process.env.GREYBEL_TEST_TOOLCHAIN_NAME = RELEASE;
    access = new DaemonAccess(await UnusedPort.find(), join(folder, 'daemon.token'));
  });

  after(async () => {
    delete process.env.GREYBEL_TEST_RELEASE_FEED;
    delete process.env.GREYBEL_TEST_TOOLCHAIN_NAME;

    if (access !== undefined) {
      const host = await DaemonHost.open(access).catch(() => undefined);

      host?.shutdown();
      await host?.channel.closeEvent;
      host?.close();
    }

    feed?.close();
    rmSync(folder, { recursive: true, force: true });
  });

  it("should install its version with the release's daemon, then run the installed version's daemon", async () => {
    const store = join(folder, 'toolchains');
    const toolchain = createToolchain(store, access);
    const progress: string[] = [];

    // Earlier development builds ran a daemon of their own from there.
    mkdirSync(join(store, '.bootstrap', RELEASE), { recursive: true });

    assert.strictEqual(await toolchain.find(), undefined);
    assert.strictEqual(await access.canConnect(), false, 'finding the toolchain started a daemon');

    const nativeToolchain = await toolchain.install((message) => progress.push(message));
    const availableToolchain = await toolchain.find();
    const connection = await DaemonConnection.open(access);

    try {
      const task = await connection.channel.send(
        new StartTask({
          program: Program.Builder,
          toolchain: nativeToolchain.request,
          arguments: [],
          kind: TaskKind.Build,
          title: 'Toolchain test',
          detached: false,
          services: [],
          relays: []
        })
      );

      assert.deepStrictEqual(
        [
          nativeToolchain.toolchain.version,
          availableToolchain?.toolchain.version,
          task.toolchainVersion,
          connection.info.toolchainFolder,
          connection.info.programPath,
          nativeToolchain.daemonCommand.program
        ],
        [RELEASE, RELEASE, RELEASE, store, resolveDaemonPath(store), resolveDaemonPath(store)]
      );
      assert.strictEqual(dirname(connection.info.programPath), join(store, RELEASE));
      assert.ok(progress.includes(`Installing greybel ${RELEASE} in ${store}`), progress.join('\n'));
      assert.ok(!existsSync(join(store, '.bootstrap')), "the development builds' daemon folder remains");
      assert.deepStrictEqual(readdirSync(join(store, '.downloads')), [], 'the installer remains');
    } finally {
      connection.close();
    }
  });

  it("should find the installed version in the store without a daemon and start the version's daemon on first use", async () => {
    const store = join(folder, 'toolchains');
    const toolchain = createToolchain(store, access);
    const host = await DaemonHost.open(access);

    host.shutdown();
    await host.channel.closeEvent;
    host.close();
    await waitFor('the daemon to stop', async () => !(await access.canConnect()));

    const nativeToolchain = await toolchain.find();

    assert.deepStrictEqual(
      [nativeToolchain?.toolchain.version, nativeToolchain?.daemonCommand.program, await access.canConnect()],
      [RELEASE, resolveDaemonPath(store), false]
    );

    await nativeToolchain!.toolchain.probe();

    const connection = await DaemonConnection.openOrStart(access, nativeToolchain!.daemonCommand);

    try {
      assert.deepStrictEqual(
        [connection.info.toolchainFolder, dirname(connection.info.programPath)],
        [store, join(store, RELEASE)]
      );
    } finally {
      connection.close();
    }
  });

  it('should download the version once when two windows install it at the same time', async () => {
    const store = join(folder, 'concurrent-toolchains');
    const concurrentAccess = new DaemonAccess(await UnusedPort.find(), join(folder, 'concurrent.token'));
    const archiveRequests = requests.filter((url) => url === archivePath).length;

    try {
      const nativeToolchains = await Promise.all(
        [createToolchain(store, concurrentAccess), createToolchain(store, concurrentAccess)].map((toolchain) =>
          toolchain.install(() => undefined)
        )
      );
      const connection = await DaemonConnection.open(concurrentAccess);

      connection.close();

      assert.deepStrictEqual(
        [
          nativeToolchains.map((nativeToolchain) => nativeToolchain.daemonCommand.program),
          requests.filter((url) => url === archivePath).length - archiveRequests,
          dirname(connection.info.programPath)
        ],
        [[0, 1].map(() => resolveDaemonPath(store)), 1, join(store, RELEASE)]
      );
    } finally {
      const host = await DaemonHost.open(concurrentAccess).catch(() => undefined);

      host?.shutdown();
      await host?.channel.closeEvent;
      host?.close();
    }
  });

  it('should skip a version folder that lacks a program', async () => {
    const store = join(folder, 'incomplete-toolchains');
    const incompleteStore = new ToolchainStore(store);

    mkdirSync(incompleteStore.resolveFolder(RELEASE), { recursive: true });

    for (const program of ['greybel', 'greybel-daemon']) {
      copyFileSync(sourceToolchain.resolveProgramPath(program), incompleteStore.resolveProgramPath(RELEASE, program));
    }

    const accessWithoutDaemon = new DaemonAccess(await UnusedPort.find(), join(folder, 'unused.token'));

    assert.strictEqual(await createToolchain(store, accessWithoutDaemon).find(), undefined);
  });

  it('should name the build command of a missing development build instead of downloading it', async () => {
    const store = join(folder, 'development-toolchains');
    const accessWithoutDaemon = new DaemonAccess(await UnusedPort.find(), join(folder, 'development.token'));
    const toolchain = new ExtensionToolchain(
      new ToolchainStore(store),
      new ReleaseFeed(feedUrl, ToolchainVersion.VERSION),
      () => accessWithoutDaemon,
      ToolchainVersion.VERSION
    );
    const requestCount = requests.length;
    const window = vscode.window as { -readonly [Key in keyof typeof vscode.window]: (typeof vscode.window)[Key] };
    const commands = vscode.commands as {
      -readonly [Key in keyof typeof vscode.commands]: (typeof vscode.commands)[Key];
    };
    const { showInformationMessage, showWarningMessage } = window;
    const { registerCommand } = commands;
    const messages: string[] = [];

    window.showInformationMessage = ((message: string) => {
      messages.push(message);

      return Promise.resolve(undefined);
    }) as typeof window.showInformationMessage;
    window.showWarningMessage = window.showInformationMessage as unknown as typeof window.showWarningMessage;
    // The extension registered the prompt's command already.
    commands.registerCommand = () => new vscode.Disposable(() => undefined);

    try {
      await new ToolchainPrompt(toolchain, new MemoryMemento()).show();
      await assert.rejects(
        toolchain.install(() => undefined),
        /make install-toolchain/
      );
    } finally {
      window.showInformationMessage = showInformationMessage;
      window.showWarningMessage = showWarningMessage;
      commands.registerCommand = registerCommand;
    }

    assert.ok(ToolchainVersion.isDevelopment(toolchain.version), toolchain.version);
    assert.strictEqual(messages.length, 1, messages.join('\n'));
    assert.ok(messages[0]!.includes('`make install-toolchain`'), messages[0]);
    assert.deepStrictEqual(requests.slice(requestCount), []);
    assert.ok(!existsSync(join(store, '.downloads')), 'the store has downloads');
  });
});

class MemoryMemento implements vscode.Memento {
  readonly #values = new Map<string, unknown>();

  keys(): readonly string[] {
    return [...this.#values.keys()];
  }

  get<T>(key: string, defaultValue?: T): T | undefined {
    return (this.#values.get(key) as T | undefined) ?? defaultValue;
  }

  update(key: string, value: unknown): Promise<void> {
    this.#values.set(key, value);

    return Promise.resolve();
  }
}
