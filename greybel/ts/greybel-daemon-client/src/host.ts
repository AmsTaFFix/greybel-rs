import type { Socket } from 'node:net';

import type { VersionRefusal } from '@typeport/duplex-client';
import { ClientStreamDriver } from '@typeport/duplex-client-driver-stream';
import { ErrorCode } from '@typeport/duplex-core';
import { ChannelError, type PreparedTransport } from '@typeport/duplex-transport';

import type { DaemonAccess } from './connection.js';
import {
  AdminChannel,
  type DaemonDescription,
  HostCredentials,
  Shutdown,
  Update,
  type UpdateResult
} from './daemon-host.client.generated.js';
import { DaemonRun } from './daemon-run.js';
import { DaemonToolchain } from './daemon-toolchain.js';
import { DaemonFailure, Incompatibility } from './session.js';
import { TokenHandshake } from './token-handshake.js';
import { UpdateRefusal } from './update-refusal.js';

const RESPONSE_TIMEOUT = 10_000;

export interface DaemonUpdater {
  /** Refuses while tasks run unless `force` stops them; rejects with `UpdateRefusal`. */
  update(version: string | undefined, requirement: string | undefined, force: boolean): Promise<UpdateResult>;
  close(): void;
}

/** Every daemon version with this major version of duplex's core accepts this connection. */
export class DaemonHost implements DaemonUpdater {
  private constructor(
    readonly channel: AdminChannel,
    /** As of the connection. */
    readonly description: DaemonDescription,
    readonly access: DaemonAccess,
    readonly owner: PreparedTransport
  ) {}

  static open(access: DaemonAccess): Promise<DaemonHost> {
    return new TokenHandshake(access.port, access.tokenFile).open(
      () => access.connect(),
      (socket, token) => DaemonHost.#openWith(access, socket, token),
      (socket) => socket.destroy()
    );
  }

  /** Falls back to the programs of the daemon's version when its duplex core is older. */
  static async openUpdater(access: DaemonAccess): Promise<DaemonUpdater> {
    try {
      return await DaemonHost.open(access);
    } catch (error) {
      if (!(error instanceof DaemonFailure) || !error.incompatibility?.isDaemonOlder) throw error;

      const toolchain = await DaemonToolchain.find(access);

      if (toolchain === undefined) throw error;

      return toolchain;
    }
  }

  static async #openWith(access: DaemonAccess, socket: Socket, token: string): Promise<DaemonHost> {
    const owner = ClientStreamDriver.adoptTcp(socket, { owned: true });

    try {
      const channel = new AdminChannel(owner.transport, { open: new HostCredentials({ token }) });

      return new DaemonHost(
        channel,
        await DaemonHost.#awaitAcknowledgement(owner, channel, access.port),
        access,
        owner
      );
    } catch (error) {
      owner.dispose();

      if (!(error instanceof DaemonFailure) || error.incompatibility === undefined) throw error;

      throw DaemonFailure.createIncompatibility(await DaemonRun.describeDaemon(access), error.incompatibility);
    }
  }

  async update(version: string | undefined, requirement: string | undefined, force: boolean): Promise<UpdateResult> {
    try {
      return await this.channel.send(new Update({ version, requirement, force }));
    } catch (error) {
      throw UpdateRefusal.createFromError(error, this.access.port);
    }
  }

  shutdown(): void {
    this.channel.send(new Shutdown());
  }

  close(): void {
    this.channel.close();
    this.owner.dispose();
  }

  static #awaitAcknowledgement(
    owner: PreparedTransport,
    channel: AdminChannel,
    port: number
  ): Promise<DaemonDescription> {
    return new Promise((resolve, reject) => {
      const settle = (result: DaemonDescription | DaemonFailure): void => {
        clearTimeout(timer);
        hooks.forEach((dispose) => dispose());

        if (result instanceof DaemonFailure) reject(result);
        else resolve(result);
      };

      const timer = setTimeout(
        () => settle(new DaemonFailure(`the daemon on port ${port} doesn't respond`)),
        RESPONSE_TIMEOUT
      );
      const hooks = [
        channel.subscribeAck((active) => settle(active.ack)),
        channel.subscribeFailure(({ reason, versionRefusal }) =>
          settle(DaemonHost.#createFailure(reason, versionRefusal, port))
        ),
        channel.subscribeClose((end) =>
          settle(new DaemonFailure(`the daemon on port ${port} closed: ${ChannelError.describe(end.reason)}`))
        )
      ];

      owner.start();
    });
  }

  static #createFailure(reason: ErrorCode, versionRefusal: VersionRefusal | undefined, port: number): DaemonFailure {
    const daemonName = `the daemon on port ${port}`;

    if (Incompatibility.isReason(reason)) {
      return DaemonFailure.createIncompatibility(daemonName, new Incompatibility(reason, versionRefusal));
    }

    if (reason === ErrorCode.Denial) {
      return new DaemonFailure(`${daemonName} refused the token; it may be another user's daemon`, false, true);
    }

    return new DaemonFailure(`${daemonName} doesn't administer itself: ${ChannelError.describe(reason)}`);
  }
}
