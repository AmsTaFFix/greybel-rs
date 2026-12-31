import { Uri, workspace } from 'vscode';
import { ChannelError } from '@typeport/duplex-transport';
import {
  ClientToolchain,
  DaemonAccess,
  DaemonConnection,
  DaemonFailure,
  type DaemonSession,
  FindToolchain,
  ProvideToolchain,
  type ToolchainInfo,
  ToolchainLookupFailure,
  ToolchainStore
} from 'greybel-daemon-client';

import { Configuration } from '../../settings/configuration';
import { NativeToolchain } from '../native-toolchain';
import { DaemonInstaller } from './installer';
import { ReleaseFeed } from './release-feed';
import { ToolchainVersion } from './version';

export class ExtensionToolchain {
  readonly store: ToolchainStore;
  readonly version: string;
  readonly #feed: ReleaseFeed;
  readonly #getAccess: () => DaemonAccess;
  readonly #installer: DaemonInstaller;
  #installation: Promise<NativeToolchain> | undefined;

  constructor(
    store = ToolchainStore.createForCurrentUser(),
    feed = new ReleaseFeed(),
    getAccess: () => DaemonAccess = () => DaemonAccess.createForPort(new Configuration().getSettings().daemon.port),
    version = ToolchainVersion.VERSION
  ) {
    this.store = store;
    this.version = version;
    this.#feed = feed;
    this.#getAccess = getAccess;
    this.#installer = new DaemonInstaller(store, feed);
  }

  createNativeToolchain(): NativeToolchain {
    return new NativeToolchain(new ClientToolchain(this.store, this.version), this.version);
  }

  /** Uses a running daemon or the versioned store without starting one. */
  async find(): Promise<NativeToolchain | undefined> {
    let daemon: DaemonSession;

    try {
      daemon = await DaemonConnection.open(this.#getAccess());
    } catch (error) {
      if (!(error instanceof DaemonFailure) || !error.isAbsent) throw error;

      return this.#findInStore();
    }

    try {
      return this.#createNativeToolchain(
        daemon,
        await daemon.channel.send(new FindToolchain({ toolchain: ToolchainVersion.createRequest(this.version) }))
      );
    } catch (error) {
      if (error instanceof ChannelError && error.failure instanceof ToolchainLookupFailure.Toolchain) return undefined;

      throw error;
    } finally {
      daemon.close();
    }
  }

  getDownloadSize(): Promise<number> {
    return this.#feed.getDownloadSize();
  }

  install(reportProgress: (message: string) => void): Promise<NativeToolchain> {
    this.#installation ??= this.#install(reportProgress).finally(() => {
      this.#installation = undefined;
    });

    return this.#installation;
  }

  async #install(reportProgress: (message: string) => void): Promise<NativeToolchain> {
    const access = this.#getAccess();
    let daemon: DaemonSession | undefined;

    // Earlier development builds started a daemon of their own from the store's `.bootstrap` folder.
    await workspace.fs
      .delete(Uri.joinPath(Uri.file(this.store.folder), '.bootstrap'), { recursive: true })
      .then(undefined, () => undefined);

    try {
      daemon = await DaemonConnection.open(access);
    } catch (error) {
      if (!(error instanceof DaemonFailure) || !error.isAbsent) throw error;
    }

    if (daemon !== undefined) return this.#installThrough(daemon, reportProgress);

    if ((await this.#findInStore()) === undefined) {
      if (ToolchainVersion.isDevelopment(this.version)) throw new Error(ToolchainVersion.describeBuild(this.version));

      await this.#installer.install(reportProgress);
    }

    const nativeToolchain = this.createNativeToolchain();

    reportProgress(`Starting greybel-daemon ${this.version}`);
    (await DaemonConnection.openOrStart(access, nativeToolchain.daemonCommand)).close();

    return nativeToolchain;
  }

  async #installThrough(daemon: DaemonSession, reportProgress: (message: string) => void): Promise<NativeToolchain> {
    try {
      reportProgress(`Installing greybel ${this.version}`);

      return this.#createNativeToolchain(
        daemon,
        await daemon.channel.send(new ProvideToolchain({ toolchain: ToolchainVersion.createRequest(this.version) }))
      );
    } catch (error) {
      if (error instanceof ChannelError && error.failure instanceof ToolchainLookupFailure.Toolchain) {
        throw new Error(error.failure.message);
      }

      throw error;
    } finally {
      daemon.close();
    }
  }

  async #findInStore(): Promise<NativeToolchain | undefined> {
    const nativeToolchain = this.createNativeToolchain();

    return (await nativeToolchain.toolchain.hasPrograms(NativeToolchain.EXTENSION_PROGRAMS))
      ? nativeToolchain
      : undefined;
  }

  /** The daemon may find a newer version that meets the request, in the store it was started with. */
  #createNativeToolchain(daemon: DaemonSession, toolchain: ToolchainInfo): NativeToolchain {
    const { toolchainFolder } = daemon.info;

    if (toolchainFolder === undefined) throw new Error('the daemon reports no toolchain store');

    return new NativeToolchain(
      new ClientToolchain(new ToolchainStore(toolchainFolder), toolchain.version),
      this.version
    );
  }
}
