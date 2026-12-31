export interface VsCodeApi {
  postMessage(message: unknown): void;
  getState(): unknown;
  setState(state: unknown): void;
}

declare function acquireVsCodeApi(): VsCodeApi;

let api: VsCodeApi | undefined;

/** VS Code lets a page acquire its API only once. */
export function getVsCodeApi(): VsCodeApi {
  api ??= acquireVsCodeApi();

  return api;
}
