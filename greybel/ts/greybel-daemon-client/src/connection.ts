import { type ExecFileException, execFile } from 'node:child_process';
import { connect, type Socket } from 'node:net';
import { homedir, tmpdir } from 'node:os';
import { dirname, join, parse } from 'node:path';
import process from 'node:process';

import { ClientStreamDriver } from '@typeport/duplex-client-driver-stream';
import { providerStreamAttachment } from '@typeport/duplex-provider-driver-stream';

import { DaemonRun } from './daemon-run.js';
import { DaemonHost } from './host.js';
import { ProgramBlock } from './program-block.js';
import { DEFAULT_PORT } from './daemon.client.generated.js';
import { DaemonFailure, DaemonSession } from './session.js';
import { TokenHandshake } from './token-handshake.js';
import type { ClientToolchain } from './toolchain.js';

/** The daemon start command can wait 40 s for its lock, 30 s for startup and 10 s for a response. */
const START_COMMAND_TIMEOUT_MS = 120_000;

export class DaemonAccess {
  static readonly DEFAULT_PORT = DEFAULT_PORT;

  constructor(
    readonly port: number,
    readonly tokenFile: string
  ) {}

  static createForPort(port: number): DaemonAccess {
    return new DaemonAccess(port, join(DataManager.createForCurrentUser().daemonFolder, `${port}.token`));
  }

  get runLockFile(): string {
    return join(dirname(this.tokenFile), `${parse(this.tokenFile).name}.run.lock`);
  }

  connect(): Promise<Socket> {
    const socket = connect({ host: '127.0.0.1', port: this.port });

    return new Promise((resolve, reject) => {
      socket.once('connect', () => resolve(socket));
      socket.once('error', () => reject(new DaemonFailure(`no daemon runs on port ${this.port}`, true)));
    });
  }

  canConnect(): Promise<boolean> {
    return this.connect().then(
      (socket) => {
        socket.destroy();

        return true;
      },
      () => false
    );
  }
}

export class DataManager {
  static readonly DAEMON_FOLDER_VARIABLE = 'GREYBEL_DAEMON_FOLDER';
  static readonly TOOLCHAINS_VARIABLE = 'GREYBEL_TOOLCHAINS';

  constructor(readonly root: string) {}

  /** Matches greybel-data-manager in Rust so both find the daemon's token in the same folder. */
  static createForCurrentUser(): DataManager {
    switch (process.platform) {
      case 'darwin':
        return new DataManager(join(homedir(), 'Library', 'Application Support', 'greybel'));
      case 'win32':
        return new DataManager(join(process.env.APPDATA || tmpdir(), 'greybel'));
      default:
        return new DataManager(join(process.env.XDG_DATA_HOME || join(homedir(), '.local', 'share'), 'greybel'));
    }
  }

  get daemonFolder(): string {
    return process.env[DataManager.DAEMON_FOLDER_VARIABLE] || join(this.root, 'daemon');
  }

  get toolchainsFolder(): string {
    return process.env[DataManager.TOOLCHAINS_VARIABLE] || join(this.root, 'toolchains');
  }

  /** One database per seed. */
  get worldsFolder(): string {
    return join(this.root, 'worlds');
  }
}

/** Runs as `program start <args> --port <port> --token-file <file> --idle-timeout <seconds>`. */
export class DaemonCommand {
  private constructor(
    readonly program: string,
    readonly args: readonly string[],
    /** 0 disables the idle timeout. */
    readonly idleTimeoutSeconds: number,
    /** Without it, connecting to an older daemon fails. */
    readonly automaticUpdate: string | undefined
  ) {}

  static fromToolchain(toolchain: ClientToolchain, idleTimeoutSeconds: number): DaemonCommand {
    return new DaemonCommand(
      toolchain.resolveProgramPath('greybel-daemon'),
      ['--toolchains', toolchain.store.folder],
      idleTimeoutSeconds,
      undefined
    );
  }

  /** Allows an older running daemon to update to `version`. */
  withAutomaticUpdate(version: string): DaemonCommand {
    return new DaemonCommand(this.program, this.args, this.idleTimeoutSeconds, version);
  }
}

export class DaemonConnection {
  static open(access: DaemonAccess): Promise<DaemonSession> {
    return new TokenHandshake(access.port, access.tokenFile).open(
      () => access.connect(),
      (socket, token) => DaemonConnection.#openWith(access, socket, token),
      (socket) => socket.destroy()
    );
  }

  static async #openWith(access: DaemonAccess, socket: Socket, token: string): Promise<DaemonSession> {
    try {
      return await DaemonSession.open(
        ClientStreamDriver.adoptTcp(socket, { additionalAttachments: [providerStreamAttachment], owned: true }),
        token,
        `The Greybel daemon on port ${access.port}`
      );
    } catch (error) {
      if (!(error instanceof DaemonFailure) || error.isAbsent || error.isDenial) throw error;

      if (error.incompatibility !== undefined) {
        throw DaemonFailure.createIncompatibility(await DaemonRun.describeDaemon(access), error.incompatibility);
      }

      // Another program can accept the socket without a Greybel acknowledgement or use another protocol.
      throw DaemonFailure.createPortConflict(access.port);
    }
  }

  static async openOrStart(access: DaemonAccess, command: DaemonCommand): Promise<DaemonSession> {
    try {
      return await DaemonConnection.#openOrUpdate(access, command);
    } catch (error) {
      if (!(error instanceof DaemonFailure) || !error.isAbsent) throw error;
    }

    await DaemonConnection.#start(access, command);

    return DaemonConnection.#openOrUpdate(access, command);
  }

  static async #openOrUpdate(access: DaemonAccess, command: DaemonCommand): Promise<DaemonSession> {
    try {
      return await DaemonConnection.open(access);
    } catch (error) {
      if (
        !(error instanceof DaemonFailure) ||
        !error.incompatibility?.isDaemonOlder ||
        command.automaticUpdate === undefined
      ) {
        throw error;
      }

      await DaemonConnection.#update(access, command.automaticUpdate);

      return DaemonConnection.open(access);
    }
  }

  static async #update(access: DaemonAccess, version: string): Promise<void> {
    const updater = await DaemonHost.openUpdater(access);

    try {
      await updater.update(version, `^${version}`, false);
    } catch (error) {
      throw new DaemonFailure(error instanceof Error ? error.message : String(error));
    } finally {
      updater.close();
    }
  }

  /**
   * `greybel-daemon start` takes the start lock, which Node cannot take directly; concurrent commands start one daemon
   * and report an unresponsive daemon.
   */
  static async #start(access: DaemonAccess, command: DaemonCommand): Promise<void> {
    const startTime = Date.now();
    const { error, stderr } = await new Promise<StartCommandResult>((resolve) => {
      try {
        execFile(
          command.program,
          [
            'start',
            ...command.args,
            '--port',
            String(access.port),
            '--token-file',
            access.tokenFile,
            '--idle-timeout',
            String(command.idleTimeoutSeconds)
          ],
          { timeout: START_COMMAND_TIMEOUT_MS, killSignal: 'SIGKILL', windowsHide: true },
          (error, _stdout, stderr) => resolve({ error, stderr })
        );
      } catch (error) {
        // Node throws the spawn errors it can't name, such as Windows refusing to start the program.
        resolve({ error: error as ExecFileException, stderr: '' });
      }
    });

    if (error === null) return;

    throw new DaemonFailure(await DaemonConnection.#describeStartFailure(command.program, error, stderr, startTime));
  }

  static async #describeStartFailure(
    program: string,
    error: ExecFileException,
    stderr: string,
    startTime: number
  ): Promise<string> {
    if (typeof error.code === 'string') {
      return `the daemon couldn't start: ${await ProgramBlock.explainSpawnError(program, error)}`;
    }

    if (error.killed) {
      const explanation =
        (await ProgramBlock.explainUnresponsiveness(program, START_COMMAND_TIMEOUT_MS)) ??
        `${program} start didn't end within ${START_COMMAND_TIMEOUT_MS / 1000} s and was stopped`;

      return `the daemon couldn't start: ${explanation}`;
    }

    if (error.signal !== undefined && error.signal !== null) {
      const explanation =
        (await ProgramBlock.explainEnd(program, error.signal, Date.now() - startTime)) ??
        `${program} start ended by ${error.signal}`;

      return `the daemon couldn't start: ${explanation}`;
    }

    return stderr.trim() || `the daemon couldn't start: ${program} start exited with code ${String(error.code)}`;
  }
}

interface StartCommandResult {
  readonly error: ExecFileException | null;
  readonly stderr: string;
}
