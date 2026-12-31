import { type LSPClient, LSPPlugin, Workspace, type WorkspaceFile } from '@codemirror/lsp-client';
import type { Text } from '@codemirror/state';
import type { EditorView } from '@codemirror/view';

export interface FileDisplay {
  display(uri: string): Promise<EditorView | null>;
}

class OpenFile implements WorkspaceFile {
  constructor(
    readonly uri: string,
    readonly languageId: string,
    public version: number,
    public doc: Text,
    readonly view: EditorView
  ) {}

  getView(): EditorView {
    return this.view;
  }
}

export class ProjectWorkspace extends Workspace {
  files: OpenFile[] = [];

  readonly #versions = new Map<string, number>();

  #display: FileDisplay | undefined;

  constructor(client: LSPClient) {
    super(client);
  }

  attach(display: FileDisplay): void {
    this.#display = display;
  }

  syncFiles(): ReturnType<Workspace['syncFiles']> {
    const updates: ReturnType<Workspace['syncFiles']>[number][] = [];

    for (const file of this.files) {
      const plugin = LSPPlugin.get(file.view);

      if (plugin === null) continue;

      const changes = plugin.unsyncedChanges;

      if (changes.empty) continue;
      updates.push({ changes, file, prevDoc: file.doc });
      file.doc = file.view.state.doc;
      file.version = this.#createVersion(file.uri);
      plugin.clear();
    }

    return updates;
  }

  openFile(uri: string, languageId: string, view: EditorView): void {
    if (this.getFile(uri) !== null) return;

    const file = new OpenFile(uri, languageId, this.#createVersion(uri), view.state.doc, view);

    this.files.push(file);
    this.client.didOpen(file);
  }

  closeFile(uri: string): void {
    const file = this.getFile(uri);

    if (file === null) return;
    this.files = this.files.filter((open) => open !== file);
    this.client.didClose(uri);
  }

  override displayFile(uri: string): Promise<EditorView | null> {
    return this.#display?.display(uri) ?? Promise.resolve(null);
  }

  #createVersion(uri: string): number {
    const version = (this.#versions.get(uri) ?? -1) + 1;

    this.#versions.set(uri, version);

    return version;
  }
}
