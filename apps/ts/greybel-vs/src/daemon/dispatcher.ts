import { Builds } from 'greybel-builder';
import {
  ChannelRole,
  ConnectService,
  ControlledTask,
  type DaemonSession,
  Program,
  ProgramName,
  RelayChannel,
  type ServiceKey,
  type ServiceUse,
  StartService,
  StartTask,
  TaskKind,
  type ToolchainRequest
} from 'greybel-daemon-client/web';
import { Documents } from 'greybel-documents-host-provider';
import { Io } from 'greybel-io-web';
import { Runtime } from 'greybel-runtime';
import { TerminalText } from 'greyhack-terminal-text';

import { Doctor } from '../doctor/doctor.client.generated';

import type { DaemonConnect } from './link';
import type { WorldService } from './world';

interface ProgramTask {
  readonly program: Program.Runtime | Program.Builder | Program.Doctor;
  readonly args: readonly string[];
  readonly kind: TaskKind;
  readonly title: string;
  readonly relays: readonly RelayChannel[];
  /** The daemon starts these before the program and appends their arguments to `args`. */
  readonly services?: readonly ServiceUse[];
}

interface ServiceTask {
  readonly program: Program.GameWatch;
  readonly args: readonly string[];
  readonly kind: TaskKind;
  readonly title: string;
  readonly relays: readonly RelayChannel[];
}

/** Without `toolchain`, the native daemon starts its own version's programs and the WebAssembly daemon its workers. */
export interface ProgramSource {
  readonly toolchain?: ToolchainRequest;
}

export class ProgramDispatcher {
  readonly world: WorldService;
  readonly #openSession: DaemonConnect;
  readonly #source: ProgramSource;

  constructor(openSession: DaemonConnect, source: ProgramSource, world: WorldService) {
    this.#openSession = openSession;
    this.#source = source;
    this.world = world;
  }

  startBuilder(): Promise<ControlledTask> {
    return this.#start({
      program: Program.Builder,
      args: [],
      kind: TaskKind.Build,
      title: 'VS Code build',
      relays: [
        new RelayChannel({ channel: Builds.channelId, programRole: ChannelRole.Provider }),
        new RelayChannel({ channel: Documents.channelId, programRole: ChannelRole.Client })
      ]
    });
  }

  /** Native only: the WebAssembly daemon has no doctor. */
  startDoctor(): Promise<ControlledTask> {
    return this.#start({
      program: Program.Doctor,
      args: [],
      kind: TaskKind.Doctor,
      title: 'VS Code doctor',
      relays: [new RelayChannel({ channel: Doctor.channelId, programRole: ChannelRole.Provider })]
    });
  }

  startRuntime(seed: string | undefined, title: string): Promise<ControlledTask> {
    return this.#start({
      program: Program.Runtime,
      args: [],
      services: seed === undefined ? [] : [this.world.createServiceUse(seed)],
      kind: TaskKind.Run,
      title,
      relays: [
        new RelayChannel({ channel: Runtime.channelId, programRole: ChannelRole.Provider }),
        new RelayChannel({ channel: TerminalText.channelId, programRole: ChannelRole.Provider }),
        new RelayChannel({ channel: Io.channelId, programRole: ChannelRole.Client }),
        new RelayChannel({ channel: Documents.channelId, programRole: ChannelRole.Client })
      ]
    });
  }

  /** Closing the returned session releases the shared service. */
  async connectService(key: ServiceKey, task: ServiceTask): Promise<DaemonSession> {
    const session = await this.#openSession();

    try {
      await session.channel.send(
        new StartService({
          key,
          program: task.program,
          toolchain: this.#source.toolchain,
          arguments: [...task.args],
          kind: task.kind,
          title: task.title,
          detached: true
        })
      );
      await session.channel.send(new ConnectService({ key, relays: [...task.relays] }));

      return session;
    } catch (error) {
      session.close();

      throw new Error(
        `the daemon couldn't start ${ProgramName.get(task.program)}: ${ProgramDispatcher.#describeError(error)}`
      );
    }
  }

  async #start(task: ProgramTask): Promise<ControlledTask> {
    const session = await this.#openSession();

    try {
      return await ControlledTask.start(
        session,
        new StartTask({
          program: task.program,
          toolchain: this.#source.toolchain,
          arguments: [...task.args],
          kind: task.kind,
          title: task.title,
          detached: false,
          services: [...(task.services ?? [])],
          relays: [...task.relays]
        })
      );
    } catch (error) {
      session.close();

      throw new Error(
        `the daemon couldn't start ${ProgramName.get(task.program)}: ${ProgramDispatcher.#describeError(error)}`
      );
    }
  }

  static #describeError(error: unknown): string {
    if (error instanceof Error) return error.message;

    return `${error?.constructor?.name ?? 'refusal'} ${JSON.stringify(error)}`;
  }
}
