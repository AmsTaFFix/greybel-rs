import { ChannelError } from '@typeport/duplex-transport';
import {
  ChannelRole,
  ConnectService,
  ControlledTask,
  type DaemonSession,
  FindService,
  Program,
  ProgramName,
  RelayChannel,
  StartService,
  ServiceConnectionFailure,
  ServiceKey,
  ServiceParameter,
  ServiceScope,
  ServiceFailure,
  ServiceUse,
  StartFailure,
  StartTask,
  TaskKind,
  StopService,
  TaskDescription,
  TaskStartupFailure,
  type ToolchainRequest
} from 'greybel-daemon-client/web';
import { World } from 'greyhack-world-operations';

import { AdminChannel, Reset, ResetFailure, WorldHost } from './world-host.client.generated.js';
import type { WorldListEntry } from './world-list.generated.js';
import {
  AdminChannel as StoreAdminChannel,
  DeleteWorld,
  DeletionFailure,
  ListWorlds,
  StoreFailure,
  WorldStore
} from './world-store.client.generated.js';

const ENDPOINT_ARGUMENT = '--world';

export interface WorldServiceOptions {
  /** The daemon's own version when absent. */
  readonly toolchain?: ToolchainRequest;
  readonly worldsFolder?: string;
  /** 0 never stops it. */
  readonly idleTimeoutSeconds: number;
}

export class WorldResetFailure extends Error {}

export class WorldAdministrationFailure extends Error {}

export class WorldActiveFailure extends WorldAdministrationFailure {}

export class WorldAbsentFailure extends WorldAdministrationFailure {}

export class WorldBusyFailure extends WorldAdministrationFailure {}

export interface WorldDescription {
  readonly entry: WorldListEntry;
  readonly isRunning: boolean;
}

/** One per seed, shared by VS Code, the web editor and the `greybel` commands. */
export class WorldServiceDescription {
  static readonly #SERVICE_NAME = 'world';

  readonly #options: WorldServiceOptions;

  constructor(options: WorldServiceOptions) {
    this.#options = options;
  }

  /** Matches the key used by the `greybel` commands. */
  getKey(seed: string): ServiceKey {
    const { worldsFolder } = this.#options;
    const parameters: ServiceParameter[] = [new ServiceParameter.Text({ value: seed })];

    if (worldsFolder !== undefined) parameters.push(new ServiceParameter.Folder({ path: worldsFolder }));

    return new ServiceKey({ name: WorldServiceDescription.#SERVICE_NAME, parameters });
  }

  createServiceUse(seed: string): ServiceUse {
    return this.#createScopedServiceUse(seed, ServiceScope.Shared);
  }

  createPrivateServiceUse(seed: string): ServiceUse {
    return this.#createScopedServiceUse(seed, ServiceScope.Task);
  }

  createTask(seed: string): TaskDescription {
    return new TaskDescription(this.#createTaskFields(seed, false));
  }

  static isWorldService(key: ServiceKey | undefined): boolean {
    return key?.name === WorldServiceDescription.#SERVICE_NAME;
  }

  async list(session: DaemonSession): Promise<WorldDescription[]> {
    return this.describeWorlds(session, await this.#sendToStore(session, (store) => store.send(new ListWorlds())));
  }

  describeWorlds(session: DaemonSession, entries: readonly WorldListEntry[]): Promise<WorldDescription[]> {
    return Promise.all(
      entries.map(async (entry) => ({ entry, isRunning: await this.#isRunning(session, entry.seed) }))
    );
  }

  async delete(session: DaemonSession, seed: string, stop: boolean): Promise<WorldListEntry> {
    const isRunning = await this.#isRunning(session, seed);

    if (isRunning && !stop) throw new WorldActiveFailure(`the world server of seed "${seed}" is running`);
    if (isRunning) await this.stop(session, seed);

    return this.#sendToStore(session, (store) => store.send(new DeleteWorld({ seed })));
  }

  async reset(session: DaemonSession, seed: string): Promise<void> {
    const key = this.getKey(seed);

    try {
      await session.channel.send(new StartService({ key, ...this.#createTaskFields(seed, false) }));
      await session.channel.send(
        new ConnectService({
          key,
          relays: [new RelayChannel({ channel: WorldHost.channelId, programRole: ChannelRole.Provider })]
        })
      );
    } catch (error) {
      throw new WorldResetFailure(
        `the world server of seed "${seed}" can't be reached: ${WorldServiceDescription.#describe(error)}`
      );
    }

    const admin = new AdminChannel(session.transport);

    try {
      await admin.send(new Reset());
    } catch (error) {
      if (error instanceof ChannelError && error.failure instanceof ResetFailure.Persistent) {
        throw new WorldResetFailure(
          `the world server of seed "${seed}" stores its world in a database, which a reset would overwrite`
        );
      }

      throw new WorldResetFailure(
        `the world of seed "${seed}" wasn't generated again: ${WorldServiceDescription.#describe(error)}`
      );
    } finally {
      admin.close();
    }
  }

  /** The next runtime starts it again. */
  async stop(session: DaemonSession, seed: string): Promise<void> {
    try {
      await session.channel.send(new StopService({ key: this.getKey(seed) }));
    } catch (error) {
      if (!(error instanceof ChannelError) || !(error.failure instanceof ServiceFailure.UnknownService)) throw error;
    }
  }

  async #sendToStore<T>(session: DaemonSession, request: (store: StoreAdminChannel) => Promise<T>): Promise<T> {
    const { toolchain, worldsFolder } = this.#options;
    const taskArguments = ['store'];

    if (worldsFolder !== undefined) taskArguments.push('--worlds', worldsFolder);

    const task = await ControlledTask.start(
      session,
      new StartTask({
        program: Program.WorldServer,
        toolchain,
        arguments: taskArguments,
        kind: TaskKind.WorldAdmin,
        title: 'Saved world administration',
        detached: false,
        services: [],
        relays: [new RelayChannel({ channel: WorldStore.channelId, programRole: ChannelRole.Provider })]
      })
    );
    const store = new StoreAdminChannel(session.transport);

    try {
      return await task.awaitStartup(store, request(store));
    } catch (error) {
      throw WorldServiceDescription.#createStoreFailure(error);
    } finally {
      store.close();
    }
  }

  static #createStoreFailure(error: unknown): unknown {
    if (!(error instanceof ChannelError)) {
      return error instanceof TaskStartupFailure ? new WorldAdministrationFailure(error.message) : error;
    }

    const failure = error.failure;

    if (failure instanceof DeletionFailure.Absent) {
      return new WorldAbsentFailure(`there is no saved world of seed "${failure.seed}"`);
    }

    if (failure instanceof DeletionFailure.Busy) {
      return new WorldBusyFailure(`another world server uses the saved world of seed "${failure.seed}"`);
    }

    if (failure instanceof DeletionFailure.Storage || failure instanceof StoreFailure.Storage) {
      return new WorldAdministrationFailure(`the saved worlds can't be managed: ${failure.message}`);
    }

    return new WorldAdministrationFailure(`the saved worlds can't be managed: ${error.message}`);
  }

  #createScopedServiceUse(seed: string, scope: ServiceScope): ServiceUse {
    return new ServiceUse({
      key: this.getKey(seed),
      task: new TaskDescription(this.#createTaskFields(seed, scope === ServiceScope.Task)),
      channel: World.channelId,
      endpointArgument: ENDPOINT_ARGUMENT,
      scope
    });
  }

  #createTaskFields(seed: string, isPrivate: boolean): TaskDescription.Fields {
    const { toolchain, worldsFolder, idleTimeoutSeconds } = this.#options;
    const args = ['--port', '0', '--seed', seed, '--idle-timeout', String(isPrivate ? 0 : idleTimeoutSeconds)];

    if (isPrivate) args.push('--memory');
    else if (worldsFolder !== undefined) args.push('--worlds', worldsFolder);

    return {
      program: Program.WorldServer,
      toolchain,
      arguments: args,
      kind: TaskKind.World,
      title: isPrivate ? `Own world of seed "${seed}"` : `World of seed "${seed}"`,
      detached: true
    };
  }

  async #isRunning(session: DaemonSession, seed: string): Promise<boolean> {
    try {
      await session.channel.send(new FindService({ key: this.getKey(seed) }));

      return true;
    } catch (error) {
      if (error instanceof ChannelError && error.failure instanceof ServiceFailure.UnknownService) return false;

      throw error;
    }
  }

  static #describe(error: unknown): string {
    if (!(error instanceof ChannelError)) return error instanceof Error ? error.message : String(error);

    const failure = error.failure;

    if (
      failure instanceof StartFailure.Spawn ||
      failure instanceof StartFailure.Toolchain ||
      failure instanceof StartFailure.Service ||
      failure instanceof ServiceConnectionFailure.Connection ||
      failure instanceof ResetFailure.Generation
    ) {
      return failure.message;
    }

    if (failure instanceof StartFailure.MissingProgram) {
      return `${failure.programFolder} has no ${ProgramName.get(failure.program)}`;
    }

    if (failure instanceof StartFailure.MissingFolder) return `the folder ${failure.folder} doesn't exist`;
    if (failure instanceof ServiceConnectionFailure.UnknownService) return "the world server isn't running";

    return error.message;
  }
}
