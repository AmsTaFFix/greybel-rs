import { execFile } from 'node:child_process';
import { stat } from 'node:fs/promises';
import { basename, dirname } from 'node:path';
import process from 'node:process';

export interface ProgramSystem {
  readonly platform: NodeJS.Platform;
  /** macOS's `com.apple.quarantine` attribute or Windows' `Zone.Identifier` stream, which browsers add to downloads. */
  hasDownloadMark(program: string): Promise<boolean>;
}

const CURRENT_SYSTEM: ProgramSystem = {
  platform: process.platform,
  hasDownloadMark(program: string): Promise<boolean> {
    switch (process.platform) {
      case 'darwin':
        return new Promise((resolve) =>
          execFile('xattr', ['-p', 'com.apple.quarantine', program], (error) => resolve(error === null))
        );
      case 'win32':
        return stat(`${program}:Zone.Identifier`).then(
          () => true,
          () => false
        );
      default:
        return Promise.resolve(false);
    }
  }
};

/**
 * Matches greybel-daemon-server's `ProgramBlock`. Node reports Windows' Defender, Smart App Control and AppLocker
 * refusals as `UNKNOWN`.
 */
export class ProgramBlock {
  /** Gatekeeper stops a blocked program before it runs and kills it once the user responds to its dialog. */
  static readonly GATEKEEPER_WINDOW = 60_000;

  static async explainSpawnError(
    program: string,
    error: unknown,
    system: ProgramSystem = CURRENT_SYSTEM
  ): Promise<string> {
    const message = error instanceof Error ? error.message : String(error);
    const code = (error as NodeJS.ErrnoException | undefined)?.code;

    if (system.platform === 'darwin' && code === 'EPERM' && (await system.hasDownloadMark(program))) {
      return `${ProgramBlock.#explainGatekeeper(program)} (${message})`;
    }

    if (system.platform === 'win32' && code === 'UNKNOWN') {
      return `${await ProgramBlock.#explainWindowsRefusal(program, system)} (${message})`;
    }

    if (system.platform === 'win32' && code === 'ENOENT') {
      return (
        `${message}; antivirus software such as Microsoft Defender may have removed it, see Windows Security › ` +
        'Virus & threat protection › Protection history'
      );
    }

    return message;
  }

  /** `duration` is in milliseconds. Gatekeeper ends a blocked program with `SIGKILL`. */
  static async explainEnd(
    program: string,
    signal: NodeJS.Signals | null,
    duration: number,
    system: ProgramSystem = CURRENT_SYSTEM
  ): Promise<string | undefined> {
    const isBlock =
      system.platform === 'darwin' &&
      signal === 'SIGKILL' &&
      duration <= ProgramBlock.GATEKEEPER_WINDOW &&
      (await system.hasDownloadMark(program));

    return isBlock ? `${ProgramBlock.#explainGatekeeper(program)} (it ended by SIGKILL)` : undefined;
  }

  /** A downloaded program that doesn't respond on macOS waits for Gatekeeper's dialog. */
  static async explainUnresponsiveness(
    program: string,
    timeout: number,
    system: ProgramSystem = CURRENT_SYSTEM
  ): Promise<string | undefined> {
    const isBlock = system.platform === 'darwin' && (await system.hasDownloadMark(program));

    return isBlock
      ? `${ProgramBlock.#explainGatekeeper(program)} (it didn't respond within ${Math.round(timeout / 1000)} s)`
      : undefined;
  }

  static #findName(program: string): string {
    return basename(program).replace(/\.exe$/i, '');
  }

  static #explainGatekeeper(program: string): string {
    return (
      `macOS blocked ${ProgramBlock.#findName(program)} because it was downloaded from the internet and isn't ` +
      'notarized. Allow it under System Settings › Privacy & Security, or remove the download mark: xattr -dr ' +
      `com.apple.quarantine "${dirname(program)}"`
    );
  }

  static async #explainWindowsRefusal(program: string, system: ProgramSystem): Promise<string> {
    const explanation =
      `Windows refused to start ${ProgramBlock.#findName(program)}; Microsoft Defender, Smart App Control or a ` +
      "policy may have blocked it. Greybel's programs aren't signed yet, which can cause false reports: check " +
      'Windows Security › Virus & threat protection › Protection history and App & browser control › Smart App ' +
      'Control, and report a false positive at https://www.microsoft.com/wdsi/filesubmission';

    if (!(await system.hasDownloadMark(program))) return explanation;

    return (
      `${explanation}. The files carry the download mark; remove it in PowerShell: ` +
      `Get-ChildItem "${dirname(program)}" | Unblock-File`
    );
  }
}
