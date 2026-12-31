import { getVsCodeApi, type VsCodeApi } from './vscode-api';

export class WebviewChannel<Request, Event> {
  readonly #api: VsCodeApi;

  constructor(api: VsCodeApi = getVsCodeApi()) {
    this.#api = api;
  }

  post(request: Request): void {
    this.#api.postMessage(request);
  }

  listen(listener: (event: Event) => void): () => void {
    const receive = ({ data }: MessageEvent<Event>) => listener(data);

    window.addEventListener('message', receive);

    return () => window.removeEventListener('message', receive);
  }

  readState(): unknown {
    return this.#api.getState();
  }

  writeState(state: unknown): void {
    this.#api.setState(state);
  }
}
