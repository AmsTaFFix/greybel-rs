import { type ConnectionState, ConnectionStateKind } from '@typeport/duplex-channel';

import {
  ClientRouter,
  DescribeTask,
  type StartTask,
  type TaskChange,
  TaskEnd,
  type TaskInfo,
  type TaskOverview,
  WatchTasks
} from './daemon.client.generated.js';
import { ProgramName } from './program-name.js';
import type { DaemonSession } from './session.js';

export class TaskStartupFailure extends Error {}

class TaskEndRouter extends ClientRouter {
  readonly #ends = new Map<bigint, TaskOverview>();
  #listener: { readonly id: bigint; readonly resolve: (task: TaskOverview) => void } | undefined;

  override handleTaskChange({ task }: TaskChange): void {
    if (task.end === undefined) return;

    if (this.#listener === undefined) this.#ends.set(task.id, task);
    else if (this.#listener.id === task.id) this.#listener.resolve(task);
  }

  awaitEnd(id: bigint): Promise<TaskOverview> {
    const end = this.#ends.get(id);

    this.#ends.clear();

    return end === undefined ? new Promise((resolve) => (this.#listener = { id, resolve })) : Promise.resolve(end);
  }
}

/** The task ends with its daemon session unless it is detached. */
export class ControlledTask {
  static readonly #LOG_LINES = 5;
  readonly #end: Promise<TaskOverview>;

  private constructor(
    readonly session: DaemonSession,
    readonly info: TaskInfo,
    end: Promise<TaskOverview>
  ) {
    this.#end = end;
  }

  /** Task end notifications can arrive before `start` returns. */
  static async start(session: DaemonSession, start: StartTask): Promise<ControlledTask> {
    const router = new TaskEndRouter();

    session.channel.use(router);
    session.channel.send(new WatchTasks());

    const info = await session.channel.send(start);

    return new ControlledTask(session, info, router.awaitEnd(info.id));
  }

  async awaitStartup<T>(channel: { readonly state: ConnectionState }, request: Promise<T>): Promise<T> {
    const end = await Promise.race([request.then(() => undefined), this.#end]);

    if (end === undefined || channel.state.kind !== ConnectionStateKind.Init) return request;

    request.catch(() => undefined);

    throw new TaskStartupFailure(await this.#describeEnd(end));
  }

  async #describeEnd(overview: TaskOverview): Promise<string> {
    const info = await this.session.channel.send(new DescribeTask({ task: overview.id })).catch(() => undefined);
    const lines = (info?.log ?? []).filter((line) => line.trim() !== '').slice(-ControlledTask.#LOG_LINES);
    const end = `${ProgramName.get(overview.program)} ${ControlledTask.#describeExit(info?.end ?? overview.end)}`;

    return lines.length === 0 ? end : `${end}: ${lines.join('\n')}`;
  }

  static #describeExit(end: TaskEnd | undefined): string {
    if (end instanceof TaskEnd.Exit) {
      return end.code === null ? 'ended without an exit code' : `exited with code ${end.code}`;
    }

    if (end instanceof TaskEnd.Termination) return `was stopped: ${end.reason}`;
    if (end instanceof TaskEnd.Failure) return `failed: ${end.message}`;

    return 'ended';
  }
}
