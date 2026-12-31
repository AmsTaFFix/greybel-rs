import { type Disposable, type TextDocumentContentProvider, type Uri, workspace } from 'vscode';

import type { ProjectServer } from './host';
import { LibraryUri } from './library-uri';

export class LibraryDocumentProvider implements TextDocumentContentProvider, Disposable {
  readonly #server: Promise<ProjectServer>;
  readonly #registration: Disposable;

  constructor(server: Promise<ProjectServer>) {
    this.#server = server;
    this.#registration = workspace.registerTextDocumentContentProvider(LibraryUri.SCHEME, this);
  }

  async provideTextDocumentContent(uri: Uri): Promise<string> {
    const server = await this.#server;
    const source = await server.sendRequest<string | null>('custom/library-module', {
      uri: LibraryUri.toProtocol(uri).toString()
    });

    return source ?? '';
  }

  dispose(): void {
    this.#registration.dispose();
  }
}
