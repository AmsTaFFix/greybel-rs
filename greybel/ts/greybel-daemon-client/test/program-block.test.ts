import { execFileSync } from 'node:child_process';
import { chmodSync, copyFileSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import process from 'node:process';

import { describe, expect, it } from 'vitest';

import {
  ClientToolchain,
  DaemonCommand,
  DaemonConnection,
  DaemonFailure,
  ProgramBlock,
  type ProgramSystem,
  ToolchainStore
} from '../src/index.js';
import { createUnusedPortAccess } from './support/daemon.js';

const PROGRAM = '/opt/greybel/greybel-daemon';
const GATEKEEPER =
  "macOS blocked greybel-daemon because it was downloaded from the internet and isn't notarized. Allow it under " +
  'System Settings › Privacy & Security, or remove the download mark: xattr -dr com.apple.quarantine "/opt/greybel"';

function createSystem(platform: NodeJS.Platform, hasDownloadMark: boolean): ProgramSystem {
  return { platform, hasDownloadMark: () => Promise.resolve(hasDownloadMark) };
}

/** Fails the test when the mark is read for a failure that doesn't depend on it. */
function createMarklessSystem(platform: NodeJS.Platform): ProgramSystem {
  return {
    platform,
    hasDownloadMark: () => Promise.reject(new Error('the download mark is read only for a matching failure'))
  };
}

function createError(code: string, message: string): NodeJS.ErrnoException {
  return Object.assign(new Error(message), { code });
}

/** What Safari writes on a download. */
function setQuarantine(program: string): void {
  execFileSync('xattr', ['-w', 'com.apple.quarantine', '0081;6b16ae3c;Safari;', program]);
}

describe('the explanation of a blocked program', () => {
  it('should blame Gatekeeper for a refused start of a downloaded program on macOS', async () => {
    const error = createError('EPERM', 'spawn EPERM');

    expect(await ProgramBlock.explainSpawnError(PROGRAM, error, createSystem('darwin', true))).toBe(
      `${GATEKEEPER} (spawn EPERM)`
    );
    expect(await ProgramBlock.explainSpawnError(PROGRAM, error, createSystem('darwin', false))).toBe('spawn EPERM');
    expect(
      await ProgramBlock.explainSpawnError(
        PROGRAM,
        createError('ENOENT', 'spawn ENOENT'),
        createMarklessSystem('darwin')
      )
    ).toBe('spawn ENOENT');
  });

  it('should blame Gatekeeper for an early SIGKILL of a downloaded program on macOS', async () => {
    expect(await ProgramBlock.explainEnd(PROGRAM, 'SIGKILL', 2_500, createSystem('darwin', true))).toBe(
      `${GATEKEEPER} (it ended by SIGKILL)`
    );
    expect(await ProgramBlock.explainEnd(PROGRAM, 'SIGKILL', 2_500, createSystem('darwin', false))).toBeUndefined();
  });

  it('should ignore other ends', async () => {
    const late = ProgramBlock.GATEKEEPER_WINDOW + 1;

    expect(await ProgramBlock.explainEnd(PROGRAM, 'SIGKILL', late, createMarklessSystem('darwin'))).toBeUndefined();
    expect(await ProgramBlock.explainEnd(PROGRAM, 'SIGTERM', 500, createMarklessSystem('darwin'))).toBeUndefined();
    expect(await ProgramBlock.explainEnd(PROGRAM, null, 500, createMarklessSystem('darwin'))).toBeUndefined();
    expect(await ProgramBlock.explainEnd(PROGRAM, 'SIGKILL', 500, createMarklessSystem('win32'))).toBeUndefined();
  });

  it('should blame Gatekeeper for an unresponsive downloaded program on macOS only', async () => {
    expect(await ProgramBlock.explainUnresponsiveness(PROGRAM, 10_000, createSystem('darwin', true))).toBe(
      `${GATEKEEPER} (it didn't respond within 10 s)`
    );
    expect(await ProgramBlock.explainUnresponsiveness(PROGRAM, 10_000, createSystem('darwin', false))).toBeUndefined();
    expect(await ProgramBlock.explainUnresponsiveness(PROGRAM, 10_000, createMarklessSystem('linux'))).toBeUndefined();
  });

  it("should name Defender, Smart App Control and policies for Windows' unnamed refusal", async () => {
    const error = createError('UNKNOWN', 'spawn UNKNOWN');
    const plainExplanation = await ProgramBlock.explainSpawnError(
      `${PROGRAM}.exe`,
      error,
      createSystem('win32', false)
    );
    const markExplanation = await ProgramBlock.explainSpawnError(`${PROGRAM}.exe`, error, createSystem('win32', true));

    expect(plainExplanation).toMatch(
      /^Windows refused to start greybel-daemon; Microsoft Defender, Smart App Control or a policy/
    );
    expect(plainExplanation).toContain('Protection history');
    expect(plainExplanation).toContain('https://www.microsoft.com/wdsi/filesubmission');
    expect(plainExplanation).not.toContain('Unblock-File');
    expect(plainExplanation).toMatch(/ \(spawn UNKNOWN\)$/);
    expect(markExplanation).toContain(
      '. The files carry the download mark; remove it in PowerShell: Get-ChildItem "/opt/greybel" | Unblock-File (spawn UNKNOWN)'
    );
  });

  it('should name antivirus software for a missing program on Windows only', async () => {
    const error = createError('ENOENT', 'spawn ENOENT');

    expect(await ProgramBlock.explainSpawnError(PROGRAM, error, createMarklessSystem('win32'))).toBe(
      'spawn ENOENT; antivirus software such as Microsoft Defender may have removed it, see Windows Security › ' +
        'Virus & threat protection › Protection history'
    );
    expect(await ProgramBlock.explainSpawnError(PROGRAM, error, createMarklessSystem('linux'))).toBe('spawn ENOENT');
  });

  it.runIf(process.platform === 'darwin')('should read the quarantine of a copy of a program', async () => {
    const folder = mkdtempSync(join(tmpdir(), 'greybel-block-'));
    const program = join(folder, 'greybel-daemon');

    try {
      copyFileSync('/usr/bin/true', program);

      expect(await ProgramBlock.explainEnd(program, 'SIGKILL', 1_000)).toBeUndefined();

      setQuarantine(program);

      expect(await ProgramBlock.explainEnd(program, 'SIGKILL', 1_000)).toMatch(
        new RegExp(`^macOS blocked greybel-daemon .* xattr -dr com\\.apple\\.quarantine "${folder}"`)
      );
    } finally {
      rmSync(folder, { recursive: true, force: true });
    }
  });

  it.runIf(process.platform === 'darwin')(
    'should explain Gatekeeper when it ends the daemon while it starts',
    async () => {
      const folder = mkdtempSync(join(tmpdir(), 'greybel-block-daemon-'));
      const toolchain = new ClientToolchain(new ToolchainStore(folder), '1.0.0');
      const program = toolchain.resolveProgramPath('greybel-daemon');

      mkdirSync(toolchain.folder);

      // The script marks itself and ends as Gatekeeper ends a blocked program, without running a quarantined file.
      writeFileSync(
        program,
        '#!/bin/sh\nxattr -w com.apple.quarantine \'0081;6b16ae3c;Safari;\' "$0"\nkill -KILL $$\n'
      );
      chmodSync(program, 0o755);

      try {
        const failure = await DaemonConnection.openOrStart(
          await createUnusedPortAccess(),
          DaemonCommand.fromToolchain(toolchain, 0)
        ).catch((error: unknown) => error);

        expect(failure).toBeInstanceOf(DaemonFailure);
        expect((failure as DaemonFailure).message).toMatch(
          /^the daemon couldn't start: macOS blocked greybel-daemon because it was downloaded/
        );
      } finally {
        rmSync(folder, { recursive: true, force: true });
      }
    }
  );

  it.runIf(process.platform === 'win32')("should read Windows' download mark of a program", async () => {
    const folder = mkdtempSync(join(tmpdir(), 'greybel-download-mark-'));
    const program = join(folder, 'greybel-daemon.exe');
    const error = createError('UNKNOWN', 'spawn UNKNOWN');

    try {
      writeFileSync(program, '');

      expect(await ProgramBlock.explainSpawnError(program, error)).not.toContain('Unblock-File');

      writeFileSync(`${program}:Zone.Identifier`, '[ZoneTransfer]\r\nZoneId=3\r\n');

      expect(await ProgramBlock.explainSpawnError(program, error)).toContain(
        `Get-ChildItem "${folder}" | Unblock-File (spawn UNKNOWN)`
      );
    } finally {
      rmSync(folder, { recursive: true, force: true });
    }
  });

  it('should report a daemon program that is missing', async () => {
    const toolchain = new ClientToolchain(new ToolchainStore(join(tmpdir(), 'greybel-absent')), '1.0.0');
    const failure = await DaemonConnection.openOrStart(
      await createUnusedPortAccess(),
      DaemonCommand.fromToolchain(toolchain, 0)
    ).catch((error: unknown) => error);

    expect(failure).toBeInstanceOf(DaemonFailure);
    expect((failure as DaemonFailure).message).toMatch(
      /^the daemon couldn't start: spawn .*greybel-daemon(\.exe)? ENOENT/
    );
  });
});
