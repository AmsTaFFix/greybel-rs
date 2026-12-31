import { chmodSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import process from 'node:process';

import { afterEach, describe, expect, it } from 'vitest';

import { ClientToolchain, DaemonCommand, DataManager, ToolchainStore } from '../src/index.js';

describe('the toolchain store', () => {
  const originalToolchainsFolder = process.env[DataManager.TOOLCHAINS_VARIABLE];

  afterEach(() => {
    if (originalToolchainsFolder === undefined) delete process.env[DataManager.TOOLCHAINS_VARIABLE];
    else process.env[DataManager.TOOLCHAINS_VARIABLE] = originalToolchainsFolder;
  });

  it('should find the programs of a release in the folder of its version', () => {
    const toolchain = new ClientToolchain(new ToolchainStore(join('/store'), 'darwin'), '1.2.3');

    expect(toolchain.resolveProgramPath('greybel-lsp')).toBe(join('/store', '1.2.3', 'greybel-lsp'));
  });

  it("should find the programs of a development build in its branch's folder of dev", () => {
    const toolchain = new ClientToolchain(new ToolchainStore(join('/store'), 'linux'), 'dev/audit-fixes');

    expect(toolchain.folder).toBe(join('/store', 'dev', 'audit-fixes'));
    expect(toolchain.resolveProgramPath('greybel-daemon')).toBe(join('/store', 'dev', 'audit-fixes', 'greybel-daemon'));
  });

  it('should name the programs of Windows with .exe', () => {
    const store = new ToolchainStore(join('/store'), 'win32');

    expect(store.resolveProgramPath('1.2.3', 'greybel-daemon')).toBe(join('/store', '1.2.3', 'greybel-daemon.exe'));
    expect(store.createDownloadPath('greybel-daemon')).toMatch(
      /[/\\]\.downloads[/\\]greybel-daemon-\d+-[0-9a-f-]+\.exe$/
    );
  });

  it('should use the store of GREYBEL_TOOLCHAINS', () => {
    process.env[DataManager.TOOLCHAINS_VARIABLE] = join('/elsewhere', 'toolchains');

    expect(ToolchainStore.createForCurrentUser().folder).toBe(join('/elsewhere', 'toolchains'));
  });

  it("should start the toolchain's greybel-daemon with its store", () => {
    const toolchain = new ClientToolchain(new ToolchainStore(join('/store'), 'darwin'), 'dev/main');
    const command = DaemonCommand.fromToolchain(toolchain, 30).withAutomaticUpdate('1.2.3');

    expect([command.program, command.args, command.idleTimeoutSeconds, command.automaticUpdate]).toEqual([
      join('/store', 'dev', 'main', 'greybel-daemon'),
      ['--toolchains', join('/store')],
      30,
      '1.2.3'
    ]);
  });

  it.runIf(process.platform !== 'win32')('should tell whether a version has the named programs', async () => {
    const folder = mkdtempSync(join(tmpdir(), 'greybel-toolchain-'));
    const toolchain = new ClientToolchain(new ToolchainStore(folder), '1.2.3');

    try {
      mkdirSync(toolchain.folder);
      writeFileSync(toolchain.resolveProgramPath('greybel-daemon'), '');

      expect(await toolchain.hasPrograms(['greybel-daemon'])).toBe(true);
      expect(await toolchain.hasPrograms(['greybel-daemon', 'greybel-lsp'])).toBe(false);
    } finally {
      rmSync(folder, { recursive: true, force: true });
    }
  });

  it('should report a missing greybel-daemon', async () => {
    const toolchain = new ClientToolchain(new ToolchainStore(join(tmpdir(), 'greybel-absent')), '1.2.3');

    await expect(toolchain.probe()).rejects.toThrow(/ENOENT/);
  });

  it.runIf(process.platform !== 'win32')("should report a greybel-daemon that can't print its version", async () => {
    const folder = mkdtempSync(join(tmpdir(), 'greybel-toolchain-'));
    const toolchain = new ClientToolchain(new ToolchainStore(folder), '1.2.3');
    const program = toolchain.resolveProgramPath('greybel-daemon');

    try {
      mkdirSync(toolchain.folder);
      writeFileSync(program, '#!/bin/sh\nexit 3\n');
      chmodSync(program, 0o755);

      await expect(toolchain.probe()).rejects.toThrow('greybel-daemon --version exited with code 3');

      writeFileSync(program, '#!/bin/sh\nexec sleep 30\n');

      await expect(toolchain.probe(1000)).rejects.toThrow("greybel-daemon --version didn't exit within 1 s");
    } finally {
      rmSync(folder, { recursive: true, force: true });
    }
  });
});
