import * as assert from 'assert';
import {
  type ClientRouter,
  DaemonFailure,
  type DaemonSession,
  type TaskChange,
  WatchTasks
} from 'greybel-daemon-client/web';

import { type DaemonEndpoint, DaemonLink } from '../../src/daemon/link';

const PORT = 41799;

class FakeSession {
  readonly messages: unknown[] = [];
  readonly routers: ClientRouter[] = [];
  readonly #closeHooks: (() => void)[] = [];
  isClosed = false;

  readonly channel = {
    use: (router: ClientRouter) => {
      this.routers.push(router);

      return this.channel;
    },
    subscribeClose: (hook: () => void) => {
      this.#closeHooks.push(hook);

      return () => {};
    },
    send: (message: unknown) => {
      this.messages.push(message);
    }
  };

  close(): void {
    this.isClosed = true;
    this.#closeHooks.forEach((hook) => hook());
  }

  end(): void {
    this.#closeHooks.forEach((hook) => hook());
  }
}

class Deferral<T> {
  readonly promise: Promise<T>;
  resolve!: (value: T) => void;
  reject!: (error: unknown) => void;

  constructor() {
    this.promise = new Promise<T>((resolve, reject) => {
      this.resolve = resolve;
      this.reject = reject;
    });
  }
}

class FakeDaemon {
  readonly controlSessions: FakeSession[] = [];
  readonly taskSessions: FakeSession[] = [];
  startCount = 0;
  startFailure: Error | undefined;
  openFailure: Error | undefined;
  startDeferral: Deferral<void> | undefined;

  createEndpoint(): DaemonEndpoint {
    return {
      port: PORT,
      openOrStart: () => this.#start(),
      open: () => this.#open()
    };
  }

  get control(): FakeSession {
    return this.controlSessions.at(-1)!;
  }

  async #start(): Promise<DaemonSession> {
    this.startCount += 1;
    await this.startDeferral?.promise;
    if (this.startFailure !== undefined) throw this.startFailure;

    const session = new FakeSession();

    this.controlSessions.push(session);

    return session as unknown as DaemonSession;
  }

  async #open(): Promise<DaemonSession> {
    const failure = this.openFailure;

    this.openFailure = undefined;
    if (failure !== undefined) throw failure;

    const session = new FakeSession();

    this.taskSessions.push(session);

    return session as unknown as DaemonSession;
  }
}

function flushEventLoop(): Promise<void> {
  return new Promise((resolve) => setImmediate(resolve));
}

describe('DaemonLink', function () {
  let daemon: FakeDaemon;
  let link: DaemonLink;
  let stateKinds: string[];

  beforeEach(function () {
    daemon = new FakeDaemon();
    link = new DaemonLink(() => daemon.createEndpoint());
    stateKinds = [];
    link.subscribeState((state) => stateKinds.push(state.kind));
  });

  afterEach(function () {
    link.dispose();
  });

  it('should start the daemon once for concurrent requests and open a session per task', async function () {
    daemon.startDeferral = new Deferral();

    const requests = Promise.all([link.open(), link.openSession(), link.openSession()]);

    await flushEventLoop();
    assert.deepStrictEqual([daemon.startCount, link.state], [1, { kind: 'starting' }]);

    daemon.startDeferral.resolve();

    const [, firstSession, secondSession] = await requests;

    assert.strictEqual(daemon.startCount, 1);
    assert.deepStrictEqual(link.state, { kind: 'running', port: PORT });
    assert.deepStrictEqual(daemon.taskSessions, [firstSession, secondSession]);
    assert.ok(daemon.control.messages[0] instanceof WatchTasks);
  });

  it('should pass task changes of the control connection to subscribers, also after a reconnect', async function () {
    const changes: TaskChange[] = [];
    const change = { task: {} } as TaskChange;

    link.subscribeTaskChange((value) => changes.push(value));
    await link.open();
    daemon.control.routers[0]!.handleTaskChange(change, () => Promise.resolve());
    daemon.control.end();
    await link.open();
    daemon.control.routers[0]!.handleTaskChange(change, () => Promise.resolve());

    assert.deepStrictEqual(changes, [change, change]);
    assert.ok(daemon.control.messages[0] instanceof WatchTasks);
  });

  it('should reconnect and start the daemon again when the control connection closes', async function () {
    await link.open();
    daemon.control.end();
    await flushEventLoop();

    assert.strictEqual(daemon.startCount, 2);
    assert.deepStrictEqual(link.state, { kind: 'running', port: PORT });
    assert.deepStrictEqual(stateKinds, ['starting', 'running', 'starting', 'running']);
  });

  it('should reconnect when a task session finds no daemon before the control connection closes', async function () {
    await link.open();
    daemon.openFailure = new DaemonFailure(`no daemon runs on port ${PORT}`, true);

    const session = await link.openSession();

    assert.strictEqual(daemon.startCount, 2);
    assert.strictEqual(daemon.controlSessions[0]!.isClosed, true);
    assert.deepStrictEqual(daemon.taskSessions, [session]);
  });

  it('should hold the failure until a retry, without retrying itself', async function () {
    daemon.startFailure = new Error('the system blocks greybel-daemon');

    await assert.rejects(link.open(), /blocks/);
    await flushEventLoop();

    assert.deepStrictEqual(link.state, { kind: 'failed', reason: 'the system blocks greybel-daemon' });
    assert.strictEqual(daemon.startCount, 1);

    daemon.startFailure = undefined;
    await link.open();

    assert.strictEqual(daemon.startCount, 2);
    assert.deepStrictEqual(link.state, { kind: 'running', port: PORT });
  });

  it('should fail the requests that wait for a failed start', async function () {
    daemon.startFailure = new Error('the daemon refused the version');

    await assert.rejects(Promise.all([link.openSession(), link.openSession()]), /refused/);

    assert.deepStrictEqual([daemon.startCount, daemon.taskSessions.length], [1, 0]);
  });

  it('should start no daemon while a replacement runs and connect after it', async function () {
    const replacement = new Deferral<string>();

    await link.open();

    const update = link.replace(() => replacement.promise);

    daemon.control.end();

    const session = link.openSession();

    await flushEventLoop();
    assert.deepStrictEqual([daemon.startCount, link.state.kind], [1, 'starting']);

    replacement.resolve('updated');

    assert.strictEqual(await update, 'updated');
    await session;
    assert.strictEqual(daemon.startCount, 2);
    assert.deepStrictEqual(link.state, { kind: 'running', port: PORT });
  });

  it('should connect after a replacement while it held a failure', async function () {
    daemon.startFailure = new Error('the daemon on port 41799 requires an update');
    await assert.rejects(link.open());
    daemon.startFailure = undefined;

    await link.replace(() => Promise.resolve());
    await flushEventLoop();

    assert.deepStrictEqual([daemon.startCount, link.state.kind], [2, 'running']);
  });

  it('should close the control connection and connect again on reconnect', async function () {
    await link.open();

    const previousControl = daemon.control;

    link.reconnect();
    await flushEventLoop();

    assert.strictEqual(previousControl.isClosed, true);
    assert.deepStrictEqual([daemon.startCount, link.state.kind], [2, 'running']);
  });

  it('should close the control connection on disposal and not reconnect', async function () {
    await link.open();
    link.dispose();
    daemon.control.end();
    await flushEventLoop();

    assert.strictEqual(daemon.control.isClosed, true);
    assert.strictEqual(daemon.startCount, 1);
    await assert.rejects(link.openSession(), /closed/);
  });

  it('should close a control connection that opens after disposal', async function () {
    daemon.startDeferral = new Deferral();

    const request = link.open();

    await flushEventLoop();
    link.dispose();
    daemon.startDeferral.resolve();

    await assert.rejects(request, /closed/);
    assert.strictEqual(daemon.control.isClosed, true);
  });
});
