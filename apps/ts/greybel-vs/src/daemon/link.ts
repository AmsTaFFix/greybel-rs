import type { Disposable } from 'vscode';
import {
  ClientRouter,
  DaemonFailure,
  type DaemonSession,
  type TaskChange,
  WatchTasks
} from 'greybel-daemon-client/web';

export type DaemonLinkState =
  | { readonly kind: 'starting' }
  | { readonly kind: 'running'; readonly port: number }
  | { readonly kind: 'failed'; readonly reason: string };

export type DaemonConnect = () => Promise<DaemonSession>;

export interface DaemonEndpoint {
  readonly port: number;
  openOrStart(): Promise<DaemonSession>;
  open(): Promise<DaemonSession>;
}

interface ControlConnection {
  readonly endpoint: DaemonEndpoint;
  readonly session: DaemonSession;
}

type Listener<T> = (value: T) => void;

class TaskChangeRouter extends ClientRouter {
  readonly #listeners: ReadonlySet<Listener<TaskChange>>;

  constructor(listeners: ReadonlySet<Listener<TaskChange>>) {
    super();
    this.#listeners = listeners;
  }

  override handleTaskChange(change: TaskChange): void {
    for (const listener of this.#listeners) listener(change);
  }
}

/**
 * The open control connection counts as activity, so the daemon doesn't stop on its idle timeout. Tasks get sessions of
 * their own, as the daemon relays program channels per connection.
 */
export class DaemonLink implements Disposable {
  readonly #createEndpoint: () => DaemonEndpoint;
  readonly #stateListeners = new Set<Listener<DaemonLinkState>>();
  readonly #taskListeners = new Set<Listener<TaskChange>>();
  #state: DaemonLinkState = { kind: 'starting' };
  #control: ControlConnection | undefined;
  #connection: Promise<ControlConnection> | undefined;
  #replacement: Promise<void> | undefined;
  #generation = 0;
  #isDisposed = false;

  constructor(createEndpoint: () => DaemonEndpoint) {
    this.#createEndpoint = createEndpoint;
  }

  get state(): DaemonLinkState {
    return this.#state;
  }

  subscribeState(listener: Listener<DaemonLinkState>): Disposable {
    this.#stateListeners.add(listener);

    return { dispose: () => this.#stateListeners.delete(listener) };
  }

  subscribeTaskChange(listener: Listener<TaskChange>): Disposable {
    this.#taskListeners.add(listener);

    return { dispose: () => this.#taskListeners.delete(listener) };
  }

  /** Concurrent calls share one start; a failed start is retried only by the next call. */
  async open(): Promise<void> {
    await this.#openControl();
  }

  async openSession(): Promise<DaemonSession> {
    const control = await this.#openControl();

    try {
      return await control.endpoint.open();
    } catch (error) {
      // The control connection's close event can arrive after the failure of the task session.
      if (!(error instanceof DaemonFailure) || !error.isAbsent || this.#control !== control) throw error;

      this.#closeControl();

      return (await this.#openControl()).endpoint.open();
    }
  }

  reconnect(): void {
    this.#generation += 1;
    this.#closeControl();
    void this.open().catch(() => {});
  }

  /** Defers connecting and starting until `update` settles, as it replaces the daemon. */
  async replace<T>(update: () => Promise<T>): Promise<T> {
    const result = update();
    const replacement = result.then(
      () => {},
      () => {}
    );

    this.#replacement = replacement;

    try {
      return await result;
    } finally {
      if (this.#replacement === replacement) this.#replacement = undefined;
      if (this.#control === undefined && !this.#isDisposed) void this.open().catch(() => {});
    }
  }

  dispose(): void {
    this.#isDisposed = true;
    this.#closeControl();
    this.#stateListeners.clear();
    this.#taskListeners.clear();
  }

  #openControl(): Promise<ControlConnection> {
    if (this.#isDisposed) return Promise.reject(new Error('the daemon connection of this window is closed'));
    if (this.#control !== undefined) return Promise.resolve(this.#control);
    if (this.#connection !== undefined) return this.#connection;

    const connection = this.#connect();
    const clear = () => {
      if (this.#connection !== connection) return;

      this.#connection = undefined;
    };

    this.#connection = connection;
    connection.then(clear, clear);

    return connection;
  }

  async #connect(): Promise<ControlConnection> {
    this.#update({ kind: 'starting' });

    try {
      while (this.#replacement !== undefined) await this.#replacement;

      const generation = this.#generation;
      const endpoint = this.#createEndpoint();
      const session = await endpoint.openOrStart();

      if (this.#isDisposed) {
        session.close();

        throw new Error('the daemon connection of this window is closed');
      }

      if (generation !== this.#generation || this.#replacement !== undefined) {
        session.close();

        return await this.#connect();
      }

      const control = { endpoint, session };

      this.#control = control;
      session.channel.use(new TaskChangeRouter(this.#taskListeners));
      session.channel.subscribeClose(() => this.#handleClose(control));
      session.channel.send(new WatchTasks());
      this.#update({ kind: 'running', port: endpoint.port });

      return control;
    } catch (error) {
      if (!this.#isDisposed) this.#update({ kind: 'failed', reason: DaemonLink.#describeError(error) });

      throw error;
    }
  }

  #handleClose(control: ControlConnection): void {
    if (this.#control !== control || this.#isDisposed) return;

    this.#control = undefined;
    void this.open().catch(() => {});
  }

  #closeControl(): void {
    const control = this.#control;

    this.#control = undefined;
    control?.session.close();
  }

  #update(state: DaemonLinkState): void {
    this.#state = state;

    for (const listener of this.#stateListeners) listener(state);
  }

  static #describeError(error: unknown): string {
    return error instanceof Error ? error.message : String(error);
  }
}
