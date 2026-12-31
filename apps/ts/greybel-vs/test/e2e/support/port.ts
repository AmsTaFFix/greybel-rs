import { connect, createServer } from 'net';

/**
 * Linux creates sockets close-on-exec (`SOCK_CLOEXEC`), but macOS has no such flag and marks them only after creating
 * them. A process that any test starts in between inherits the probe's listener, which then outlives the probe and
 * accepts the connections meant for the test's daemon. A port that still accepts connections after the probe closed
 * its server went to such a process, so the search skips it.
 */
export class UnusedPort {
  static readonly #ATTEMPTS = 16;
  static readonly #CONNECT_TIMEOUT_MS = 1000;

  static async find(): Promise<number> {
    for (let attempt = 0; attempt < UnusedPort.#ATTEMPTS; attempt++) {
      const port = await UnusedPort.#probe();

      if (!(await UnusedPort.#acceptsConnections(port))) return port;
    }

    throw new Error('no unused port that no inherited listener accepts connections on');
  }

  static #probe(): Promise<number> {
    return new Promise((resolve, reject) => {
      const server = createServer();

      server.once('error', reject);
      server.listen(0, '127.0.0.1', () => {
        const address = server.address();

        server.close(() => resolve(typeof address === 'object' && address !== null ? address.port : 0));
      });
    });
  }

  static #acceptsConnections(port: number): Promise<boolean> {
    return new Promise((resolve) => {
      const socket = connect({ host: '127.0.0.1', port });
      const finish = (accepts: boolean) => {
        socket.destroy();
        resolve(accepts);
      };

      socket.setTimeout(UnusedPort.#CONNECT_TIMEOUT_MS, () => finish(false));
      socket.once('connect', () => finish(true));
      socket.once('error', () => finish(false));
    });
  }
}
