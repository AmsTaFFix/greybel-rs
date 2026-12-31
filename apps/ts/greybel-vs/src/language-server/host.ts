import type { Disposable } from 'vscode';

export interface ProjectServer {
  sendRequest<R>(method: string, params: unknown): Promise<R>;
}

export interface LanguageServerHost extends Disposable {
  start(): Promise<ProjectServer>;
}
