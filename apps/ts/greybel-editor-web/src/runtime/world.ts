import type { ServiceUse } from 'greybel-daemon-client/web';
import { WorldServiceDescription } from 'greybel-runtime-client';

import type { PageDaemon } from '../daemon.js';

export class WorldService {
  readonly #daemon: PageDaemon;
  readonly #description = new WorldServiceDescription({ idleTimeoutSeconds: 0 });

  #seed: string;

  constructor(seed: string, daemon: PageDaemon) {
    this.#daemon = daemon;
    this.#seed = seed;
  }

  get seed(): string {
    return this.#seed;
  }

  createServiceUse(): ServiceUse {
    return this.#description.createServiceUse(this.#seed);
  }

  async reset(seed: string): Promise<void> {
    const previousSeed = this.#seed;

    if (seed !== previousSeed) {
      await this.#stop(previousSeed);
      this.#seed = seed;

      return;
    }

    const session = await this.#daemon.connect();

    try {
      await this.#description.reset(session, seed);
    } finally {
      session.close();
    }
  }

  close(): Promise<void> {
    return this.#stop(this.#seed);
  }

  async #stop(seed: string): Promise<void> {
    const session = await this.#daemon.connect();

    try {
      await this.#description.stop(session, seed);
    } finally {
      session.close();
    }
  }
}
