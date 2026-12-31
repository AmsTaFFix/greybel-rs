import { runInNewContext } from 'node:vm';

export class WorkerScope extends EventTarget {
  /** Its first message adds the listener that receives the next ones, as a Typeport 1.0 worker does. */
  static readonly SCRIPT = `
export default async function init() {
  const listen = () => self.addEventListener('message', ({ data }) => self.receive(data));

  self.addEventListener(
    'message',
    ({ data }) => {
      self.receive(data);
      Promise.resolve().then(listen);
    },
    { once: true }
  );
}
`;

  readonly messages: unknown[] = [];
  readonly #handleMessage: (data: unknown, scope: WorkerScope) => void;

  constructor(handleMessage: (data: unknown, scope: WorkerScope) => void) {
    super();
    this.#handleMessage = handleMessage;
  }

  run(script: string): void {
    runInNewContext(script, { self: this, MessageEvent, setTimeout });
  }

  postMessage(data: unknown): void {
    this.dispatchEvent(new MessageEvent('message', { data }));
  }

  receive(data: unknown): void {
    this.messages.push(data);
    this.#handleMessage(data, this);
  }
}
