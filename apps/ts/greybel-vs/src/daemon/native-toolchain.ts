import { type ClientToolchain, DaemonCommand, DEFAULT_IDLE_TIMEOUT_SECONDS } from 'greybel-daemon-client';
import type { ToolchainRequest } from 'greybel-daemon-client/web';

import { Configuration } from '../settings/configuration';
import { ToolchainVersion } from './toolchain/version';

export class NativeToolchain {
  static readonly EXTENSION_PROGRAMS = ['greybel-daemon', 'greybel-lsp'] as const;

  constructor(
    readonly toolchain: ClientToolchain,
    readonly toolchainName = ToolchainVersion.VERSION
  ) {}

  get request(): ToolchainRequest {
    return ToolchainVersion.createRequest(this.toolchainName);
  }

  get daemonCommand(): DaemonCommand {
    const command = DaemonCommand.fromToolchain(this.toolchain, DEFAULT_IDLE_TIMEOUT_SECONDS);
    const isUpdateAutomatic =
      new Configuration().getSettings().daemon.autoUpdate && !ToolchainVersion.isDevelopment(this.toolchainName);

    return isUpdateAutomatic ? command.withAutomaticUpdate(this.toolchainName) : command;
  }

  get languageServerPath(): string {
    return this.toolchain.resolveProgramPath('greybel-lsp');
  }
}
