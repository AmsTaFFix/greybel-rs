import vscode from 'vscode';

import type { GameWatchConnection, GameWatchService } from '../../../game/watch';
import * as gameWatch from '../../../game/game-watch.client.generated';
import { Configuration } from '../../../settings/configuration';
import { StatusReportText } from '../../../setup/report-text';
import type { SetupTool } from '../../../setup/tool';
import type { GameSession, GameState } from '../../messages';

export class GameMonitor implements vscode.Disposable {
  readonly #tool: SetupTool;
  readonly #gameWatch: GameWatchService;
  readonly #changes = new vscode.EventEmitter<void>();
  readonly #reachabilityChanges = new vscode.EventEmitter<void>();
  #state: GameState;
  #refresh: Promise<void> | undefined;
  #isRefreshQueued = false;
  #sessionCheck: Promise<void> | undefined;
  #isWatchActive = false;
  #connection: GameWatchConnection | undefined;

  readonly onDidChange = this.#changes.event;
  readonly onDidChangeReachability = this.#reachabilityChanges.event;

  constructor(tool: SetupTool, gameWatch: GameWatchService) {
    this.#tool = tool;
    this.#gameWatch = gameWatch;
    this.#state = {
      installText: null,
      installFailure: null,
      session: null,
      sessionFailure: null,
      port: new Configuration().getSettings().createIngame.port,
      isCheckActive: false
    };
  }

  get state(): GameState {
    return this.#state;
  }

  refresh(): Promise<void> {
    if (this.#refresh !== undefined) {
      this.#isRefreshQueued = true;

      return this.#refresh;
    }

    this.#refresh = this.#read().finally(() => {
      const isRefreshQueued = this.#isRefreshQueued;

      this.#refresh = undefined;
      this.#isRefreshQueued = false;
      if (!isRefreshQueued) return;

      void this.refresh();
    });

    return this.#refresh;
  }

  refreshSession(): Promise<void> {
    if (!this.#isWatchActive) return Promise.resolve();

    this.#sessionCheck ??= this.#watchSession().finally(() => {
      this.#sessionCheck = undefined;
    });

    return this.#sessionCheck;
  }

  startSessionWatch(): void {
    this.#isWatchActive = true;
  }

  stopSessionWatch(): void {
    this.#isWatchActive = false;
    this.#connection?.close();
    this.#connection = undefined;
  }

  dispose(): void {
    this.stopSessionWatch();
    this.#changes.dispose();
    this.#reachabilityChanges.dispose();
  }

  async #read(): Promise<void> {
    this.#update({ isCheckActive: true });

    const [installResult] = await Promise.allSettled([this.#tool.readStatus(), this.refreshSession()]);

    this.#update({
      installText: installResult.status === 'fulfilled' ? StatusReportText.write(installResult.value) : null,
      installFailure: installResult.status === 'rejected' ? GameMonitor.#describeError(installResult.reason) : null,
      isCheckActive: false
    });
  }

  async #watchSession(): Promise<void> {
    const port = new Configuration().getSettings().createIngame.port;

    try {
      if (this.#connection?.port === port) {
        this.#showSession(port, await this.#connection.watch());

        return;
      }

      this.#connection?.close();
      this.#connection = undefined;

      let current: GameWatchConnection | undefined;
      const { connection, state } = await this.#gameWatch.open(port, {
        onStateChange: (change) => {
          if (current === undefined || this.#connection !== current) return;

          this.#showSession(port, change);
        },
        onUnexpectedClose: () => {
          if (current === undefined) return;

          this.#endSessionWatch(current);
        }
      });

      current = connection;
      if (!this.#isWatchActive) {
        connection.close();

        return;
      }

      this.#connection = connection;
      this.#showSession(port, state);
    } catch (error) {
      this.#showFailure(port, error);
    }
  }

  #endSessionWatch(connection: GameWatchConnection): void {
    if (this.#connection !== connection) return;

    this.#connection = undefined;
    if (!this.#isWatchActive) return;

    void this.refreshSession();
  }

  #showSession(port: number, state: gameWatch.GameState): void {
    this.#showSessionState({
      port,
      session:
        state instanceof gameWatch.GameState.Session
          ? ({
              hookVersion: state.value.hookVersion,
              targetHookVersion: state.value.targetHookVersion,
              gameVersion: state.value.gameVersion,
              hasPlayer: state.value.hasPlayer,
              isSinglePlayer: state.value.isSinglePlayer
            } satisfies GameSession)
          : null,
      sessionFailure: state instanceof gameWatch.GameState.Unreachable ? state.message : null
    });
  }

  #showFailure(port: number, error: unknown): void {
    this.#showSessionState({ port, session: null, sessionFailure: GameMonitor.#describeError(error) });
  }

  #showSessionState(sessionState: Partial<GameState>): void {
    if (GameMonitor.#isSame(sessionState, this.#state)) return;

    const isReachable = this.#state.session !== null;

    this.#update(sessionState);
    if ((this.#state.session !== null) === isReachable) return;

    this.#reachabilityChanges.fire();
  }

  static #isSame(changes: Partial<GameState>, state: GameState): boolean {
    return JSON.stringify({ ...state, ...changes }) === JSON.stringify(state);
  }

  #update(changes: Partial<GameState>): void {
    this.#state = { ...this.#state, ...changes };
    this.#changes.fire();
  }

  static #describeError(error: unknown): string {
    return error instanceof Error ? error.message : String(error);
  }
}
