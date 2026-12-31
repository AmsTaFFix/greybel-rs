import { parentPort, workerData } from 'worker_threads';

export interface NodeWorkerData {
  readonly script: string;
  readonly href: string;
}

if (parentPort !== null) {
  const port = parentPort;
  const { script, href } = workerData as NodeWorkerData;
  const target = new EventTarget();

  Object.assign(globalThis, {
    self: globalThis,
    location: new URL(href),
    addEventListener: target.addEventListener.bind(target),
    removeEventListener: target.removeEventListener.bind(target),
    dispatchEvent: target.dispatchEvent.bind(target),
    postMessage: (message: unknown, transfer?: Transferable[]) =>
      port.postMessage(message, transfer as Parameters<typeof port.postMessage>[1])
  });

  // Node's ports are event targets too, whose events carry the transferred ports.
  (port as unknown as EventTarget).addEventListener('message', (event) => {
    const { data, ports } = event as MessageEvent;

    target.dispatchEvent(new MessageEvent('message', { data, ports: [...ports] }));
  });

  require(script);
}
