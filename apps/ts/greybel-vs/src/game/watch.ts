import { ChannelRole, Program, RelayChannel, ServiceKey, ServiceParameter, TaskKind } from 'greybel-daemon-client/web';

import type { ProgramDispatcher } from '../daemon/dispatcher';
import {
  EditorChannel,
  EditorRouter,
  type GameState,
  type GameStateChange,
  GameWatch,
  WatchGame
} from './game-watch.client.generated';

export interface GameWatchObserver {
  readonly onStateChange: (state: GameState) => void;
  readonly onUnexpectedClose: () => void;
}

class GameWatchEditor extends EditorRouter {
  readonly #onStateChange: (state: GameState) => void;

  constructor(onStateChange: (state: GameState) => void) {
    super();
    this.#onStateChange = onStateChange;
  }

  override handleGameStateChange({ state }: GameStateChange): void {
    this.#onStateChange(state);
  }
}

/** The daemon shares one `greyhack-game-watch` service per message-hook port. */
export class GameWatchConnection {
  static readonly SERVICE_NAME = 'game-watch';

  readonly port: number;
  readonly #channel: EditorChannel;
  readonly #close: () => void;
  readonly #removeEndHook: () => void;

  private constructor(port: number, channel: EditorChannel, close: () => void, removeEndHook: () => void) {
    this.port = port;
    this.#channel = channel;
    this.#close = close;
    this.#removeEndHook = removeEndHook;
  }

  static async open(
    dispatcher: ProgramDispatcher,
    port: number,
    observer: GameWatchObserver
  ): Promise<{ readonly connection: GameWatchConnection; readonly state: GameState }> {
    const session = await dispatcher.connectService(
      new ServiceKey({
        name: GameWatchConnection.SERVICE_NAME,
        parameters: [new ServiceParameter.Port({ port })]
      }),
      {
        program: Program.GameWatch,
        args: ['--port', String(port)],
        kind: TaskKind.GameWatch,
        title: `Game watch on port ${port}`,
        relays: [new RelayChannel({ channel: GameWatch.channelId, programRole: ChannelRole.Provider })]
      }
    );
    const channel = new EditorChannel(session.transport).use(new GameWatchEditor(observer.onStateChange));
    const close = () => {
      channel.close();
      session.close();
    };

    try {
      const state = await channel.send(new WatchGame());

      return {
        connection: new GameWatchConnection(port, channel, close, channel.subscribeClose(observer.onUnexpectedClose)),
        state
      };
    } catch (error) {
      close();

      throw error;
    }
  }

  /** The service retries an unreachable game connection. */
  watch(): Promise<GameState> {
    return this.#channel.send(new WatchGame());
  }

  close(): void {
    this.#removeEndHook();
    this.#close();
  }
}

export class GameWatchService {
  readonly #dispatcher: ProgramDispatcher;

  constructor(dispatcher: ProgramDispatcher) {
    this.#dispatcher = dispatcher;
  }

  open(
    port: number,
    observer: GameWatchObserver
  ): Promise<{ readonly connection: GameWatchConnection; readonly state: GameState }> {
    return GameWatchConnection.open(this.#dispatcher, port, observer);
  }
}
