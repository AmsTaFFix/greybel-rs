import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdirSync, mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { inject } from 'vitest';

import {
  ClientToolchain,
  DaemonAccess,
  DaemonCommand,
  DaemonHost,
  Program,
  ProgramName,
  TaskKind,
  type TaskDescription,
  ToolchainStore
} from '../../src/index.js';
import { UnusedPort } from './port.js';

export const BUILD_TIMEOUT = 600_000;

export const EXAMPLES = ['example-daemon', 'endpoint-service', 'older-daemon'];

const SERVICE_STAND_IN = { example: 'endpoint-service', program: Program.WorldServer };

export const SERVICE: TaskDescription.Fields = {
  program: Program.WorldServer,
  arguments: [],
  kind: TaskKind.Run,
  title: 'Address service',
  detached: true
};

export function getExamplesFolder(): string {
  const target = process.env.CARGO_TARGET_DIR ?? inject('target');

  return join(target, 'debug', 'examples');
}

export function buildExamples(): void {
  execFileSync(
    'cargo',
    ['build', '--quiet', '--package', 'greybel-daemon-server', ...EXAMPLES.flatMap((name) => ['--example', name])],
    { cwd: inject('rust'), stdio: 'inherit' }
  );
}

export const TOOLCHAIN_VERSION = '0.0.1';

const EXECUTABLE_SUFFIX = process.platform === 'win32' ? '.exe' : '';
/** A store version is complete only with all of greybel-toolchain's `ReleaseArchive::PROGRAMS`. */
const RELEASE_PROGRAMS = [
  'greybel',
  'greybel-daemon',
  'greybel-runtime',
  'greybel-builder',
  'greybel-doctor',
  'greyhack-world-server',
  'greyhack-game-watch',
  'greybel-lsp'
];

let sharedStore: string | undefined;

export function createToolchainStore(): string {
  const folder = mkdtempSync(join(tmpdir(), 'greybel-daemon-client-toolchains-'));
  const versionFolder = join(folder, TOOLCHAIN_VERSION);

  mkdirSync(versionFolder);

  for (const program of RELEASE_PROGRAMS) copyExample('example-daemon', join(versionFolder, program));
  copyExample(SERVICE_STAND_IN.example, join(versionFolder, ProgramName.get(SERVICE_STAND_IN.program)));

  return folder;
}

export function copyExample(example: string, program: string): void {
  copyFileSync(join(getExamplesFolder(), example + EXECUTABLE_SUFFIX), program + EXECUTABLE_SUFFIX);
}

/** The store's `greybel-daemon` is the example daemon. */
export function createDaemonCommand(store = (sharedStore ??= createToolchainStore())): DaemonCommand {
  return DaemonCommand.fromToolchain(new ClientToolchain(new ToolchainStore(store), TOOLCHAIN_VERSION), 30);
}

export async function createUnusedPortAccess(): Promise<DaemonAccess> {
  const port = await UnusedPort.find();

  return new DaemonAccess(port, join(mkdtempSync(join(tmpdir(), 'greybel-daemon-ts-')), `${port}.token`));
}

export async function shutdown(access: DaemonAccess): Promise<void> {
  const host = await DaemonHost.open(access);

  host.shutdown();
  await host.channel.closeEvent;
  host.close();
}

export function escapeRegExp(text: string): string {
  return text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}
