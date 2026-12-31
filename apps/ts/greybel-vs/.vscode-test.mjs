import { defineConfig } from '@vscode/test-cli';
import { execFileSync } from 'child_process';
import { createHash } from 'crypto';
import dotenv from 'dotenv';
import { cpSync, mkdirSync, readdirSync, readFileSync, realpathSync, rmSync, symlinkSync, writeFileSync } from 'fs';
import { tmpdir } from 'os';
import { join, relative, resolve } from 'path';

import toolchainName from './scripts/toolchain-name.cjs';

const { ToolchainName } = toolchainName;
const EXTENSION = resolve(import.meta.dirname);
const REPOSITORY = resolve(EXTENSION, '../../..');
const SUFFIX = process.platform === 'win32' ? '.exe' : '';
const TEST_ENV = dotenv.parse(readFileSync(join(EXTENSION, '.env.test')));
const PROGRAMS = [
  'greybel',
  'greybel-daemon',
  'greybel-runtime',
  'greybel-builder',
  'greybel-doctor',
  'greyhack-world-server',
  'greyhack-game-watch',
  'greybel-lsp'
];

/**
 * Test folders and daemon ports derive from the checkout path to isolate concurrent checkouts. Fixed paths let a later
 * run stop the previous daemon and replace its files.
 */
class Checkout {
  static #ID = createHash('sha256').update(EXTENSION).digest('hex').slice(0, 8);
  // macOS limits VS Code's user-data socket path to 103 characters.
  static #FOLDER = join(tmpdir(), `greybel-vs-${Checkout.#ID}`);
  static PORT = 42_000 + (Number.parseInt(Checkout.#ID.slice(0, 4), 16) % 3000) * 2;
  static #FIXTURE_OUTPUTS = new Set(['.vscode', 'build', 'dist', 'greybel.json']);

  static join(name) {
    return join(Checkout.#FOLDER, name);
  }

  static lock() {
    const file = Checkout.join('run.pid');

    mkdirSync(Checkout.#FOLDER, { recursive: true });

    for (;;) {
      try {
        writeFileSync(file, String(process.pid), { flag: 'wx' });
        break;
      } catch (error) {
        if (error.code !== 'EEXIST') throw error;
      }

      const pid = Number(readFileSync(file, 'utf8'));

      if (Checkout.#isRunning(pid)) {
        throw new Error(`Another test run of this checkout runs as process ${pid}: wait for it to end.`);
      }

      rmSync(file, { force: true });
    }

    process.on('exit', () => rmSync(file, { force: true }));
  }

  // A fresh copy discards invalid output from interrupted runs. Resolve its path so macOS file events use /private/var.
  static copyFixture(name) {
    const copy = createFolder(Checkout.join(name));
    const fixture = join(EXTENSION, 'test', 'e2e', 'fixture');

    cpSync(fixture, copy, {
      recursive: true,
      filter: (path) => !Checkout.#FIXTURE_OUTPUTS.has(relative(fixture, path))
    });

    return realpathSync(copy);
  }

  static #isRunning(pid) {
    if (!Number.isInteger(pid) || pid <= 0) return false;

    try {
      process.kill(pid, 0);

      return true;
    } catch (error) {
      return error.code === 'EPERM';
    }
  }
}

const DAEMON_FOLDER = Checkout.join('daemon');
const DAEMON_PORT = Checkout.PORT;
const WEB_ASSEMBLY_DAEMON_FOLDER = Checkout.join('wasm-daemon');
const WEB_ASSEMBLY_DAEMON_PORT = Checkout.PORT + 1;
const STORE = Checkout.join('toolchains');
const WEB_ASSEMBLY_STORE = Checkout.join('wasm-toolchains');
const USER_DATA = Checkout.join('user-data');
const WEB_ASSEMBLY_USER_DATA = Checkout.join('wasm-user-data');
const WORLDS = Checkout.join('worlds');

/** The install stops this store's daemon of the same build before it replaces the programs. */
function installStore() {
  execFileSync(process.env.REMAN ?? 'reman', ['run', 'generate', '--task', 'toolchain'], {
    cwd: REPOSITORY,
    env: {
      ...process.env,
      GREYBEL_TOOLCHAINS: STORE,
      GREYBEL_DAEMON_FOLDER: DAEMON_FOLDER,
      TOOLCHAIN_PROFILE: 'debug'
    },
    stdio: 'inherit'
  });
}

function createFolder(folder) {
  rmSync(folder, { recursive: true, force: true });
  mkdirSync(folder, { recursive: true });

  return folder;
}

function stopDaemon(store, folder, port) {
  const daemon = join(store, ...ToolchainName.read().split('/'), `greybel-daemon${SUFFIX}`);

  execFileSync(daemon, ['stop', '--port', String(port)], {
    env: { ...process.env, GREYBEL_DAEMON_FOLDER: folder },
    stdio: 'inherit'
  });
}

/** Non-executable placeholders of the build's programs force the WebAssembly fallback. */
function createStoreWithoutNativePrograms() {
  const store = createFolder(WEB_ASSEMBLY_STORE);
  const folder = join(store, ...ToolchainName.read().split('/'));

  mkdirSync(folder, { recursive: true });

  for (const program of PROGRAMS) {
    writeFileSync(join(folder, `${program}${SUFFIX}`), '', { mode: 0o644 });
  }

  return store;
}

/** dist/ and the desktop tests are copied because VS Code resolves them by real path. */
function createExtensionWithoutNativePrograms() {
  const copy = join(EXTENSION, '.vscode-test', 'webassembly-extension');

  rmSync(copy, { recursive: true, force: true });
  mkdirSync(copy, { recursive: true });

  // Windows creates junctions without privileges, but no file symlinks.
  for (const entry of readdirSync(EXTENSION, { withFileTypes: true })) {
    if (entry.name === 'dist' || entry.name === 'out' || entry.name === '.vscode-test') continue;
    if (entry.isDirectory()) symlinkSync(join(EXTENSION, entry.name), join(copy, entry.name), 'junction');
    else cpSync(join(EXTENSION, entry.name), join(copy, entry.name));
  }

  cpSync(join(EXTENSION, 'out', 'test', 'desktop'), join(copy, 'out', 'test', 'desktop'), { recursive: true });

  cpSync(join(EXTENSION, 'dist'), join(copy, 'dist'), { recursive: true });

  return copy;
}

/**
 * VS Code's default user data folder lies inside this repository, so Git makes VS Code watch it for the fixture
 * workspace. VS Code's own writes there overflow macOS's file events, which drops the fixture's changes the build watch
 * tests wait for. The daemon port is a user setting, as the window retains its daemon connection until it closes and
 * reconnects when the port changes.
 */
function createUserData(path, daemonPort) {
  const folder = createFolder(path);

  mkdirSync(join(folder, 'User'));
  writeFileSync(
    join(folder, 'User', 'settings.json'),
    JSON.stringify({ 'git.enabled': false, 'greybel.daemon.port': daemonPort })
  );

  return folder;
}

// Run activation tests before any other file activates the extension.
const shared = {
  files: ['out/test/desktop/activation.test.js', 'out/test/desktop/**/*.test.js'],
  // SwiftShader provides WebGL2 on GPU-less CI runners; `=true` stops VS Code from reading the workspace folder as
  // the switch's value.
  launchArgs: [
    '--disable-extensions',
    '--disable-gpu',
    '--use-angle=swiftshader',
    '--disable-backgrounding-occluded-windows',
    '--disable-renderer-backgrounding',
    '--enable-unsafe-swiftshader=true',
    '--use-inmemory-secretstorage',
    '--use-mock-keychain'
  ],
  mocha: { ui: 'bdd', timeout: 60_000 }
};

Checkout.lock();
installStore();
stopDaemon(STORE, DAEMON_FOLDER, DAEMON_PORT);
stopDaemon(STORE, WEB_ASSEMBLY_DAEMON_FOLDER, WEB_ASSEMBLY_DAEMON_PORT);

export default defineConfig([
  {
    ...shared,
    label: 'desktop',
    workspaceFolder: Checkout.copyFixture('fixture'),
    launchArgs: [...shared.launchArgs, `--user-data-dir=${createUserData(USER_DATA, DAEMON_PORT)}`],
    env: {
      ...TEST_ENV,
      GREYBEL_WORLDS: createFolder(WORLDS),
      GREYBEL_TOOLCHAINS: STORE,
      GREYBEL_DAEMON_FOLDER: DAEMON_FOLDER
    }
  },
  {
    ...shared,
    label: 'desktop-webassembly',
    launchArgs: [
      ...shared.launchArgs,
      `--user-data-dir=${createUserData(WEB_ASSEMBLY_USER_DATA, WEB_ASSEMBLY_DAEMON_PORT)}`
    ],
    files: [
      '.vscode-test/webassembly-extension/out/test/desktop/activation.test.js',
      '.vscode-test/webassembly-extension/out/test/desktop/**/*.test.js'
    ],
    extensionDevelopmentPath: createExtensionWithoutNativePrograms(),
    workspaceFolder: Checkout.copyFixture('wasm-fixture'),
    env: {
      ...TEST_ENV,
      GREYBEL_TEST_WEB_ASSEMBLY: '1',
      GREYBEL_TOOLCHAINS: createStoreWithoutNativePrograms(),
      GREYBEL_DAEMON_FOLDER: WEB_ASSEMBLY_DAEMON_FOLDER
    }
  }
]);
