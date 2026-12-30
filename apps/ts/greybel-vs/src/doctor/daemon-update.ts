import {
  type DaemonAccess,
  DaemonHost,
  type DaemonUpdater,
  type TaskSummary,
  UpdateRefusal,
  type UpdateResult
} from 'greybel-daemon-client';

import type { DaemonLink } from '../daemon/link';

export type TaskStopConsent = (message: string, tasks: readonly TaskSummary[]) => Promise<boolean>;

export class DaemonUpdate {
  readonly #getAccess: () => DaemonAccess;
  readonly #requestTaskStop: TaskStopConsent;
  readonly #link: DaemonLink | undefined;

  constructor(getAccess: () => DaemonAccess, requestTaskStop: TaskStopConsent, link?: DaemonLink) {
    this.#getAccess = getAccess;
    this.#requestTaskStop = requestTaskStop;
    this.#link = link;
  }

  /** The daemon refuses while tasks run unless `requestTaskStop` lets it stop them. */
  run(version: string, reportProgress: (message: string) => void): Promise<UpdateResult> {
    if (this.#link === undefined) return this.#replace(version, reportProgress);

    return this.#link.replace(() => this.#replace(version, reportProgress));
  }

  async #replace(version: string, reportProgress: (message: string) => void): Promise<UpdateResult> {
    const access = this.#getAccess();

    reportProgress(`Replacing the daemon on port ${access.port} with the daemon of greybel ${version}`);

    const updater = await DaemonHost.openUpdater(access);

    try {
      return await this.#update(updater, version, reportProgress);
    } finally {
      updater.close();
    }
  }

  async #update(
    updater: DaemonUpdater,
    version: string,
    reportProgress: (message: string) => void
  ): Promise<UpdateResult> {
    try {
      return await updater.update(version, `^${version}`, false);
    } catch (error) {
      if (!(error instanceof UpdateRefusal) || error.tasks === undefined) throw error;

      const { message, tasks } = error;

      if (!(await this.#requestTaskStop(message, tasks))) throw error;

      reportProgress(`Stopping ${tasks.length === 1 ? 'the task' : `${tasks.length} tasks`} and replacing the daemon`);

      return updater.update(version, `^${version}`, true);
    }
  }
}
