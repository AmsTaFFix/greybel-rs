import { ChannelError } from '@typeport/duplex-transport';

import { TaskSummary, UpdateFailure } from './daemon-host.client.generated.js';

export class UpdateRefusal extends Error {
  static readonly #BUSY_TEXT = 'requires an update but has running tasks';
  /** What `greybel daemon update` prints in every release since 1.0.0. */
  static readonly #TASK_LIST = new RegExp(`${UpdateRefusal.#BUSY_TEXT}: (.*)\\. Wait for them to end`, 's');

  private constructor(
    message: string,
    /** Running tasks that block an update without `force`. */
    readonly tasks?: readonly TaskSummary[]
  ) {
    super(message);
  }

  static createFromError(error: unknown, port: number): UpdateRefusal {
    const failure = error instanceof ChannelError ? error.failure : undefined;

    if (failure instanceof UpdateFailure.Busy) return UpdateRefusal.#createBusy(port, failure.tasks);

    if (
      failure instanceof UpdateFailure.Toolchain ||
      failure instanceof UpdateFailure.Replacement ||
      failure instanceof UpdateFailure.Unavailable
    ) {
      return UpdateRefusal.create(port, failure.message);
    }

    return UpdateRefusal.createClosure(port, String(error));
  }

  /** `text` is the error of the daemon's own `greybel daemon update`, which already names the port. */
  static createFromCommand(text: string, port: number): UpdateRefusal {
    const list = UpdateRefusal.#TASK_LIST.exec(text)?.[1];

    return list === undefined
      ? new UpdateRefusal(text)
      : UpdateRefusal.#createBusy(port, UpdateRefusal.#parseTasks(list));
  }

  static create(port: number, message: string): UpdateRefusal {
    return new UpdateRefusal(`The Greybel daemon on port ${port} couldn't be updated: ${message}`);
  }

  static createClosure(port: number, reason?: string): UpdateRefusal {
    const suffix = reason === undefined ? '' : `: ${reason}`;

    return new UpdateRefusal(`The connection to the Greybel daemon on port ${port} closed during its update${suffix}`);
  }

  static #createBusy(port: number, tasks: readonly TaskSummary[]): UpdateRefusal {
    const list = tasks.map((task) => `${task.id} (${task.title})`).join(', ');

    return new UpdateRefusal(`The Greybel daemon on port ${port} ${UpdateRefusal.#BUSY_TEXT}: ${list}.`, tasks);
  }

  static #parseTasks(list: string): TaskSummary[] {
    return list.split(/(?<=\)), (?=\d+ \()/).map((task) => {
      const [id = ''] = task.split(' ', 1);

      return new TaskSummary({ id: BigInt(id), title: task.slice(id.length + 2, -1) });
    });
  }
}
