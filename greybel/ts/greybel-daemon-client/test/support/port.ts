import { connect, createServer } from 'node:net';

/**
 * Linux uses `SOCK_CLOEXEC`; macOS marks sockets close-on-exec only after creation. A child spawned during the probe
 * can inherit its listener, so reject ports that accept connections after the probe closes.
 */
export class UnusedPort {
  static readonly #ATTEMPTS = 16;
  static readonly #CONNECT_TIMEOUT = 1000;

  static async find(): Promise<number> {
    for (let attempt = 0; attempt < UnusedPort.#ATTEMPTS; attempt++) {
      const port = await UnusedPort.#probe();

      if (!(await UnusedPort.#canConnect(port))) return port;
    }

    throw new Error('could not find a loopback port without an inherited listener');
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

  static #canConnect(port: number): Promise<boolean> {
    return new Promise((resolve) => {
      const socket = connect({ host: '127.0.0.1', port });
      const finish = (result: boolean) => {
        socket.destroy();
        resolve(result);
      };

      socket.setTimeout(UnusedPort.#CONNECT_TIMEOUT, () => finish(false));
      socket.once('connect', () => finish(true));
      socket.once('error', () => finish(false));
    });
  }
}
