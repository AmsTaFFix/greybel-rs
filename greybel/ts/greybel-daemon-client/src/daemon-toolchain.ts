import { type ExecFileException, execFile } from 'node:child_process';
import { dirname } from 'node:path';
import process from 'node:process';

import { type DaemonAccess, DataManager } from './connection.js';
import { UpdateResult } from './daemon-host.client.generated.js';
import { DaemonRun } from './daemon-run.js';
import type { DaemonUpdater } from './host.js';
import { ProgramBlock } from './program-block.js';
import { ClientToolchain, ToolchainStore } from './toolchain.js';
import { UpdateRefusal } from './update-refusal.js';

/** Updates a daemon with an older duplex core through its own programs. */
export class DaemonToolchain implements DaemonUpdater {
  /** An update can download the version's programs. */
  static readonly #COMMAND_TIMEOUT_MS = 300_000;
  static readonly #PROGRAM = 'greybel';
  static readonly #FAILURE_LABEL = /^Daemon error: /;

  private constructor(
    readonly pid: number,
    readonly toolchain: ClientToolchain,
    readonly access: DaemonAccess
  ) {}

  static async find(access: DaemonAccess): Promise<DaemonToolchain | undefined> {
    const run = await DaemonRun.find(access);

    if (run?.toolchainFolder === undefined) return undefined;

    return new DaemonToolchain(
      run.pid,
      new ClientToolchain(new ToolchainStore(run.toolchainFolder), run.toolchain),
      access
    );
  }

  /** `greybel daemon update` has no option for `requirement`. */
  async update(version: string | undefined, _requirement: string | undefined, force: boolean): Promise<UpdateResult> {
    const { port } = this.access;
    const args = ['daemon', 'update', '--port', String(port)];

    if (version !== undefined) args.push('--version', version);
    if (force) args.push('--force');

    await this.#run(args);

    const replacement = await DaemonRun.find(this.access);

    if (replacement === undefined) throw UpdateRefusal.createClosure(port);

    return new UpdateResult({
      version: replacement.toolchain,
      pid: replacement.pid,
      isReplacement: replacement.pid !== this.pid
    });
  }

  close(): void {}

  async #run(args: readonly string[]): Promise<void> {
    const { port, tokenFile } = this.access;
    const program = this.toolchain.resolveProgramPath(DaemonToolchain.#PROGRAM);

    if (!(await this.toolchain.hasPrograms([DaemonToolchain.#PROGRAM]))) {
      throw UpdateRefusal.create(port, `${program} is missing; end process ${this.pid} to stop the daemon`);
    }

    const { error, stderr } = await new Promise<CommandResult>((resolve) => {
      try {
        execFile(
          program,
          args,
          {
            env: { ...process.env, [DataManager.DAEMON_FOLDER_VARIABLE]: dirname(tokenFile) },
            timeout: DaemonToolchain.#COMMAND_TIMEOUT_MS,
            killSignal: 'SIGKILL',
            windowsHide: true
          },
          (error, _stdout, stderr) => resolve({ error, stderr })
        );
      } catch (error) {
        // Node throws the spawn errors it can't name, such as Windows refusing to start the program.
        resolve({ error: error as ExecFileException, stderr: '' });
      }
    });

    if (error === null) return;

    if (typeof error.code === 'string') {
      const explanation = await ProgramBlock.explainSpawnError(program, error);

      throw UpdateRefusal.create(port, `${program} can't start: ${explanation}`);
    }

    if (error.killed) {
      throw UpdateRefusal.create(
        port,
        `${program} didn't end within ${DaemonToolchain.#COMMAND_TIMEOUT_MS / 1000} s and was stopped`
      );
    }

    const text = stderr.trim().replace(DaemonToolchain.#FAILURE_LABEL, '');

    if (text !== '') throw UpdateRefusal.createFromCommand(text, port);

    throw UpdateRefusal.create(
      port,
      `${program} ${error.signal ? `ended by ${error.signal}` : `exited with code ${String(error.code)}`}`
    );
  }
}

interface CommandResult {
  readonly error: ExecFileException | null;
  readonly stderr: string;
}
