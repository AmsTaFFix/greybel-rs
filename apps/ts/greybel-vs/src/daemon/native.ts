import * as vscode from 'vscode';
import { DaemonAccess, DaemonConnection, DaemonFailure, type DaemonSession } from 'greybel-daemon-client';
import { WorldServiceDescription } from 'greybel-runtime-client';

import { Configuration, SECTION } from '../settings/configuration';
import type { NativeToolchain } from './native-toolchain';
import { ProgramDispatcher } from './dispatcher';
import { type DaemonEndpoint, DaemonLink } from './link';
import { WorldService, WorldStorage } from './world';
import { WorldFolder } from './world-folder';

export class NativeDaemon implements vscode.Disposable {
  readonly link: DaemonLink;
  readonly dispatcher: ProgramDispatcher;
  readonly worldStorage: WorldStorage;
  readonly #toolchain: NativeToolchain;
  readonly #onFailure: (failure: DaemonFailure) => void;
  readonly #configurationListener: vscode.Disposable;

  constructor(
    toolchain: NativeToolchain,
    onFailure: (failure: DaemonFailure) => void = () => {},
    getAccess = () => DaemonAccess.createForPort(new Configuration().getSettings().daemon.port)
  ) {
    const openSession = () => this.link.openSession();
    const createDescription = () => this.#createWorldDescription();

    this.#toolchain = toolchain;
    this.#onFailure = onFailure;
    this.link = new DaemonLink(() => this.#createEndpoint(getAccess()));
    this.dispatcher = new ProgramDispatcher(
      openSession,
      { toolchain: toolchain.request },
      WorldService.createNative(openSession, createDescription, () => getAccess().port)
    );
    this.worldStorage = new WorldStorage(this.link, createDescription);
    this.#configurationListener = vscode.workspace.onDidChangeConfiguration((event) => {
      if (!event.affectsConfiguration(`${SECTION}.daemon.port`)) return;

      this.link.reconnect();
    });
  }

  dispose(): void {
    this.#configurationListener.dispose();
    this.link.dispose();
  }

  #createEndpoint(access: DaemonAccess): DaemonEndpoint {
    return {
      port: access.port,
      openOrStart: () => this.#report(DaemonConnection.openOrStart(access, this.#toolchain.daemonCommand)),
      open: () => this.#report(DaemonConnection.open(access))
    };
  }

  async #report(connection: Promise<DaemonSession>): Promise<DaemonSession> {
    try {
      return await connection;
    } catch (error) {
      if (error instanceof DaemonFailure) this.#onFailure(error);

      throw error;
    }
  }

  /** The daemon runs world servers in its own folder, so they get an absolute folder. */
  #createWorldDescription(): WorldServiceDescription {
    const { idleTimeout, folder } = new Configuration().getSettings().world;

    return new WorldServiceDescription({
      toolchain: this.#toolchain.request,
      worldsFolder: new WorldFolder(folder, process.env[WorldFolder.VARIABLE]).resolve(
        vscode.workspace.workspaceFolders?.[0]?.uri
      ),
      idleTimeoutSeconds: idleTimeout
    });
  }
}
