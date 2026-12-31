import type { ConnectionFailure, VersionRefusal } from '@typeport/duplex-client';
import { ErrorCode } from '@typeport/duplex-core';
import { ChannelError, type PreparedTransport, type Transport } from '@typeport/duplex-transport';

import { ClientChannel, DaemonCredentials, type DaemonInfo } from './daemon.client.generated.js';

const RESPONSE_TIMEOUT = 10_000;

export class Incompatibility {
  constructor(
    readonly reason: ErrorCode,
    readonly versionRefusal: VersionRefusal | undefined
  ) {}

  static isReason(reason: ErrorCode): boolean {
    return reason === ErrorCode.VersionMismatch || reason === ErrorCode.UnsupportedVersion;
  }

  get isDaemonOlder(): boolean {
    return this.versionRefusal?.isProviderUpdate ?? false;
  }

  toString(): string {
    return this.versionRefusal?.toString() ?? ChannelError.describe(this.reason);
  }
}

export class DaemonFailure extends Error {
  constructor(
    message: string,
    /** Starting the daemon may resolve it. */
    readonly isAbsent = false,
    /** A daemon that started meanwhile may have replaced the token. */
    readonly isDenial = false,
    readonly incompatibility?: Incompatibility
  ) {
    super(message);
  }

  static createPortConflict(port: number): DaemonFailure {
    return new DaemonFailure(
      `port ${port} is used by another program or another user's Greybel daemon; choose another port with --daemon-port or ` +
        'GREYBEL_DAEMON_PORT, or with greybel.daemon.port in VS Code'
    );
  }

  static createIncompatibility(daemonName: string, incompatibility: Incompatibility): DaemonFailure {
    return new DaemonFailure(`${daemonName}: ${incompatibility.toString()}`, false, false, incompatibility);
  }
}

/** Channels of a controlled task are opened on `transport`. */
export class DaemonSession {
  readonly #close: () => void;

  private constructor(
    readonly transport: Transport,
    readonly channel: ClientChannel,
    readonly info: DaemonInfo,
    close: () => void
  ) {
    this.#close = close;
  }

  /** Starts the transport before waiting for its acknowledgement. */
  static async open(
    owner: PreparedTransport,
    token: string,
    daemonName: string,
    close: () => void = () => {}
  ): Promise<DaemonSession> {
    const { transport } = owner;
    const dispose = () => {
      owner.dispose();
      close();
    };

    try {
      const channel = new ClientChannel(transport, { open: new DaemonCredentials({ token }) });
      const info = await DaemonSession.#awaitAcknowledgement(owner, channel, daemonName);

      return new DaemonSession(transport, channel, info, dispose);
    } catch (error) {
      dispose();

      throw error;
    }
  }

  /** Ends the tasks it controls unless they are detached. */
  close(): void {
    this.channel.close();
    this.#close();
  }

  static #awaitAcknowledgement(
    owner: PreparedTransport,
    channel: ClientChannel,
    daemonName: string
  ): Promise<DaemonInfo> {
    return new Promise((resolve, reject) => {
      const settle = (result: DaemonInfo | DaemonFailure): void => {
        clearTimeout(timer);
        hooks.forEach((dispose) => dispose());

        if (result instanceof DaemonFailure) reject(result);
        else resolve(result);
      };

      const timer = setTimeout(() => settle(new DaemonFailure(`${daemonName} doesn't respond`)), RESPONSE_TIMEOUT);
      const hooks = [
        channel.subscribeAck((active) => settle(active.ack)),
        channel.subscribeFailure((failure) => settle(DaemonSession.#createFailure(failure, daemonName))),
        channel.subscribeClose((end) => settle(DaemonSession.#createFailure({ reason: end.reason }, daemonName)))
      ];

      owner.start();
    });
  }

  static #createFailure(
    { reason, versionRefusal }: Pick<ConnectionFailure, 'reason'> & Partial<Pick<ConnectionFailure, 'versionRefusal'>>,
    daemonName: string
  ): DaemonFailure {
    switch (reason) {
      case ErrorCode.Denial:
        return new DaemonFailure(`${daemonName} refused the token; it may be another user's daemon`, false, true);
      case ErrorCode.ClosedChannel:
      case ErrorCode.ConnectionLoss:
        return new DaemonFailure(`${daemonName} closed the connection during shutdown`, true);
      case ErrorCode.VersionMismatch:
      case ErrorCode.UnsupportedVersion:
        return DaemonFailure.createIncompatibility(daemonName, new Incompatibility(reason, versionRefusal));
      default:
        return new DaemonFailure(`${daemonName} uses another protocol than the Greybel daemon`);
    }
  }
}
