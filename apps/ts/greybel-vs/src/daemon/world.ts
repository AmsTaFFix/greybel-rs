import type { Disposable } from 'vscode';
import type { ServiceUse } from 'greybel-daemon-client/web';
import {
  type WorldDescription as SavedWorldDescription,
  type WorldListEntry,
  WorldServiceDescription
} from 'greybel-runtime-client';

import type { DaemonConnect, DaemonLink } from './link';

export type WorldDescription =
  | { readonly kind: 'shared'; readonly seed: string; readonly port: number }
  | { readonly kind: 'memory'; readonly seed: string };

export class WorldService {
  readonly #openSession: DaemonConnect;
  readonly #createDescription: () => WorldServiceDescription;
  readonly #describe: (seed: string) => WorldDescription;
  #lastRun: { readonly description: WorldServiceDescription; readonly seed: string } | undefined;
  #lastWorld: WorldDescription | undefined;

  private constructor(
    openSession: DaemonConnect,
    createDescription: () => WorldServiceDescription,
    describe: (seed: string) => WorldDescription
  ) {
    this.#openSession = openSession;
    this.#createDescription = createDescription;
    this.#describe = describe;
  }

  static createNative(
    openSession: DaemonConnect,
    createDescription: () => WorldServiceDescription,
    getPort: () => number
  ): WorldService {
    return new WorldService(openSession, createDescription, (seed) => ({ kind: 'shared', seed, port: getPort() }));
  }

  /** The world servers run in workers of this window and aren't saved. */
  static createWebAssembly(openSession: DaemonConnect): WorldService {
    const description = new WorldServiceDescription({ idleTimeoutSeconds: 0 });

    return new WorldService(
      openSession,
      () => description,
      (seed) => ({ kind: 'memory', seed })
    );
  }

  get lastWorld(): WorldDescription | undefined {
    return this.#lastWorld;
  }

  createServiceUse(seed: string): ServiceUse {
    const description = this.#createDescription();

    this.#lastRun = { description, seed };
    this.#lastWorld = this.#describe(seed);

    return description.createServiceUse(seed);
  }

  /** Interrupts the programs running in the world of the last run, including those of other clients. */
  async reset(): Promise<void> {
    if (this.#lastRun === undefined) return;

    const session = await this.#openSession();

    try {
      await this.#lastRun.description.reset(session, this.#lastRun.seed);
    } finally {
      session.close();
    }
  }
}

export class WorldStorage {
  readonly #link: DaemonLink;
  readonly #createDescription: () => WorldServiceDescription;

  constructor(link: DaemonLink, createDescription: () => WorldServiceDescription) {
    this.#link = link;
    this.#createDescription = createDescription;
  }

  async list(): Promise<SavedWorldDescription[]> {
    const session = await this.#link.openSession();

    try {
      return await this.#createDescription().list(session);
    } finally {
      session.close();
    }
  }

  async delete(seed: string, stop: boolean): Promise<void> {
    const session = await this.#link.openSession();

    try {
      await this.#createDescription().delete(session, seed, stop);
    } finally {
      session.close();
    }
  }

  async describeWorlds(entries: readonly WorldListEntry[]): Promise<SavedWorldDescription[]> {
    const session = await this.#link.openSession();

    try {
      return await this.#createDescription().describeWorlds(session, entries);
    } finally {
      session.close();
    }
  }

  subscribeWorldServerChange(listener: () => void): Disposable {
    return this.#link.subscribeTaskChange(({ task }) => {
      if (!WorldServiceDescription.isWorldService(task.service)) return;

      listener();
    });
  }
}
