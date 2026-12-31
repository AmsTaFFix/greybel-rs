import { URI, Utils } from 'vscode-uri';

type Listener<T> = (value: T) => unknown;

/** vscode-uri implements VS Code's `Uri`, with the file paths of the system the tests run on. */
export class Uri {
  readonly path: string;
  readonly #uri: URI;

  constructor(path: string, uri = URI.file(path)) {
    this.path = path;
    this.#uri = uri;
  }

  get fsPath(): string {
    return this.#uri.fsPath;
  }

  get scheme(): string {
    return this.#uri.scheme;
  }

  get authority(): string {
    return this.#uri.authority;
  }

  static file(path: string): Uri {
    const uri = URI.file(path);

    return new Uri(uri.path, uri);
  }

  static parse(value: string): Uri {
    return new Uri(value.replace(/^file:\/\//, ''));
  }

  static joinPath(base: Uri, ...segments: string[]): Uri {
    const uri = Utils.joinPath(base.#uri, ...segments);

    return new Uri([base.path, ...segments].join('/'), uri);
  }

  with(change: { readonly path: string }): Uri {
    return new Uri(change.path);
  }

  toString(): string {
    return this.path;
  }
}

export class EventEmitter<T> {
  readonly #listeners = new Set<Listener<T>>();

  readonly event = (listener: Listener<T>): { dispose(): void } => {
    this.#listeners.add(listener);

    return { dispose: () => this.#listeners.delete(listener) };
  };

  fire(value: T): void {
    for (const listener of this.#listeners) listener(value);
  }

  dispose(): void {
    this.#listeners.clear();
  }
}

export class Position {
  readonly line: number;
  readonly character: number;

  constructor(line: number, character: number) {
    this.line = line;
    this.character = character;
  }
}

export class Range {
  readonly start: Position;
  readonly end: Position;

  constructor(start: Position, end: Position) {
    this.start = start;
    this.end = end;
  }
}

export enum FileType {
  Unknown = 0,
  File = 1,
  Directory = 2,
  SymbolicLink = 64
}

export class RelativePattern {
  readonly baseUri: Uri;
  readonly pattern: string;

  constructor(base: Uri, pattern: string) {
    this.baseUri = base;
    this.pattern = pattern;
  }
}

export interface FileSearch {
  readonly include: string | RelativePattern;
  readonly exclude: string | undefined;
}

export enum ViewColumn {
  Active = -1,
  Beside = -2,
  One = 1,
  Two = 2,
  Three = 3
}

export interface ShowOptions {
  readonly viewColumn: ViewColumn;
  readonly preserveFocus?: boolean;
}

export class FakeWebview {
  readonly cspSource = 'vscode-resource:';
  readonly messages: unknown[] = [];
  readonly #listeners: Listener<unknown>[] = [];
  html = '';

  asWebviewUri(uri: Uri): Uri {
    return uri;
  }

  postMessage(message: unknown): Promise<boolean> {
    this.messages.push(message);

    return Promise.resolve(true);
  }

  onDidReceiveMessage(listener: Listener<unknown>): { dispose(): void } {
    this.#listeners.push(listener);

    return { dispose: () => undefined };
  }

  receive(message: unknown): void {
    for (const listener of this.#listeners) listener(message);
  }
}

export class FakeWebviewPanel {
  readonly viewType: string;
  readonly title: string;
  readonly options: unknown;
  readonly showOptions: ViewColumn | ShowOptions;
  readonly webview = new FakeWebview();
  readonly #disposeListeners: Listener<void>[] = [];
  readonly #viewStateListeners: Listener<void>[] = [];
  /** VS Code resolves `Beside` to a real column; this fake takes column 2 for it. */
  viewColumn: ViewColumn | undefined;
  revealCount = 0;
  isDisposed = false;

  constructor(viewType: string, title: string, showOptions: ViewColumn | ShowOptions, options: unknown) {
    this.viewType = viewType;
    this.title = title;
    this.showOptions = showOptions;
    this.options = options;

    const column = typeof showOptions === 'object' ? showOptions.viewColumn : showOptions;

    this.viewColumn = column === ViewColumn.Beside ? ViewColumn.Two : column;
  }

  move(column: ViewColumn): void {
    this.viewColumn = column;
    for (const listener of this.#viewStateListeners) listener();
  }

  onDidChangeViewState(listener: Listener<void>): { dispose(): void } {
    this.#viewStateListeners.push(listener);

    return { dispose: () => undefined };
  }

  reveal(): void {
    this.revealCount++;
  }

  onDidDispose(listener: Listener<void>): { dispose(): void } {
    this.#disposeListeners.push(listener);

    return { dispose: () => undefined };
  }

  dispose(): void {
    if (this.isDisposed) return;

    this.isDisposed = true;
    this.viewColumn = undefined;
    for (const listener of this.#disposeListeners) listener();
  }
}

export interface Notification {
  readonly severity: 'information' | 'warning' | 'error';
  readonly message: string;
  readonly items: readonly string[];
}

export interface OpenDocument {
  readonly uri: Uri;
  readonly selection: Range | undefined;
}

export interface CommandCall {
  readonly command: string;
  readonly args: readonly unknown[];
}

export const commands = {
  calls: [] as CommandCall[],
  registerCommand(): { dispose(): void } {
    return { dispose: () => undefined };
  },
  executeCommand(command: string, ...args: unknown[]): Promise<undefined> {
    commands.calls.push({ command, args });

    return Promise.resolve(undefined);
  }
};

export const debug = {
  registerDebugConfigurationProvider(): { dispose(): void } {
    return { dispose: () => undefined };
  }
};

export const window = {
  panels: [] as FakeWebviewPanel[],
  notifications: [] as Notification[],
  openDocuments: [] as OpenDocument[],
  warningSelection: undefined as string | undefined,
  activeTextEditor: undefined,
  visibleTextEditors: [],
  registerWebviewViewProvider(): { dispose(): void } {
    return { dispose: () => undefined };
  },
  onDidChangeWindowState(): { dispose(): void } {
    return { dispose: () => undefined };
  },
  onDidChangeActiveTextEditor(): { dispose(): void } {
    return { dispose: () => undefined };
  },
  createWebviewPanel(
    viewType: string,
    title: string,
    showOptions: ViewColumn | ShowOptions,
    options: unknown
  ): FakeWebviewPanel {
    const panel = new FakeWebviewPanel(viewType, title, showOptions, options);

    window.panels.push(panel);

    return panel;
  },
  showInformationMessage(message: string, ...items: string[]): Promise<undefined> {
    window.notifications.push({ severity: 'information', message, items });

    return Promise.resolve(undefined);
  },
  showWarningMessage(message: string, ...items: string[]): Promise<string | undefined> {
    window.notifications.push({ severity: 'warning', message, items });

    return Promise.resolve(window.warningSelection);
  },
  showErrorMessage(message: string, ...items: string[]): Promise<undefined> {
    window.notifications.push({ severity: 'error', message, items });

    return Promise.resolve(undefined);
  },
  showTextDocument(uri: Uri, options?: { readonly selection?: Range }): Promise<void> {
    window.openDocuments.push({ uri, selection: options?.selection });

    return Promise.resolve();
  }
};

export enum ConfigurationTarget {
  Global = 1,
  Workspace = 2,
  WorkspaceFolder = 3
}

export class FileSystemError extends Error {
  readonly code: string;

  constructor(message: string, code: string) {
    super(message);
    this.code = code;
  }
}

type FileEvent = 'create' | 'change' | 'delete';

class FakeFileSystemWatcher {
  readonly listeners: Record<FileEvent, Listener<Uri>[]> = { create: [], change: [], delete: [] };
  readonly #watchers: Set<FakeFileSystemWatcher>;

  constructor(watchers: Set<FakeFileSystemWatcher>) {
    this.#watchers = watchers;
    watchers.add(this);
  }

  onDidCreate(listener: Listener<Uri>): { dispose(): void } {
    return this.#listen('create', listener);
  }

  onDidChange(listener: Listener<Uri>): { dispose(): void } {
    return this.#listen('change', listener);
  }

  onDidDelete(listener: Listener<Uri>): { dispose(): void } {
    return this.#listen('delete', listener);
  }

  dispose(): void {
    this.#watchers.delete(this);
  }

  #listen(event: FileEvent, listener: Listener<Uri>): { dispose(): void } {
    this.listeners[event].push(listener);

    return { dispose: () => undefined };
  }
}

/** Tests control event delivery to reproduce late configuration events. */
class FakeWorkspace {
  readonly files = new Map<string, string>();
  readonly settings = new Map<string, unknown>();
  readonly fileSearches: FileSearch[] = [];
  readonly workspaceFolders = [{ uri: new Uri('/project'), name: 'project', index: 0 }];
  readonly #watchers = new Set<FakeFileSystemWatcher>();
  readonly #configurationListeners: Listener<{ affectsConfiguration(section: string): boolean }>[] = [];
  readonly #updateQueue: string[] = [];

  readonly fs = {
    readFile: async (uri: Uri): Promise<Uint8Array> => {
      const text = this.files.get(uri.path);

      if (text === undefined) throw new FileSystemError(`${uri.path} doesn't exist`, 'FileNotFound');

      return new TextEncoder().encode(text);
    },
    writeFile: async (uri: Uri, content: Uint8Array): Promise<void> => {
      this.files.set(uri.path, new TextDecoder().decode(content));
    },
    rename: async (source: Uri, target: Uri): Promise<void> => {
      this.files.set(target.path, this.files.get(source.path)!);
      this.files.delete(source.path);
    },
    delete: async (uri: Uri): Promise<void> => {
      this.files.delete(uri.path);
    },
    stat: async (uri: Uri): Promise<{ readonly type: FileType }> => {
      if (this.files.has(uri.path)) return { type: FileType.File };
      if ([...this.files.keys()].some((path) => path.startsWith(`${uri.path}/`))) return { type: FileType.Directory };

      throw new FileSystemError(`${uri.path} doesn't exist`, 'FileNotFound');
    }
  };

  findFiles(include: string | RelativePattern, exclude?: string): Promise<Uri[]> {
    this.fileSearches.push({ include, exclude });

    return Promise.resolve([]);
  }

  asRelativePath(uri: Uri): string {
    const folder = this.workspaceFolders.find((item) => uri.path.startsWith(`${item.uri.path}/`));

    return folder === undefined ? uri.path : uri.path.slice(folder.uri.path.length + 1);
  }

  createFileSystemWatcher(): FakeFileSystemWatcher {
    return new FakeFileSystemWatcher(this.#watchers);
  }

  getWorkspaceFolder(uri: Uri): (typeof this.workspaceFolders)[number] | undefined {
    return this.workspaceFolders.find((folder) => uri.path.startsWith(`${folder.uri.path}/`));
  }

  getConfiguration(section: string) {
    return {
      get: (key: string, defaultValue?: unknown) => this.settings.get(key) ?? defaultValue,
      inspect: (key: string) => ({ key: `${section}.${key}`, workspaceFolderValue: this.settings.get(key) }),
      update: async (key: string, value: unknown) => {
        if (value === undefined) this.settings.delete(key);
        else this.settings.set(key, value);
        this.#updateQueue.push(`${section}.${key}`);
      }
    };
  }

  onDidChangeConfiguration(listener: Listener<{ affectsConfiguration(section: string): boolean }>): {
    dispose(): void;
  } {
    this.#configurationListeners.push(listener);

    return {
      dispose: () => this.#configurationListeners.splice(this.#configurationListeners.indexOf(listener), 1)
    };
  }

  onDidChangeWorkspaceFolders(): { dispose(): void } {
    return { dispose: () => undefined };
  }

  fireFileEvent(uri: Uri, event: FileEvent): void {
    for (const watcher of this.#watchers) for (const listener of watcher.listeners[event]) listener(uri);
  }

  fireConfigurationEvent(sections?: readonly string[]): void {
    const keys = sections ?? this.#updateQueue.splice(0);
    const event = { affectsConfiguration: (section: string) => keys.includes(section) };

    for (const listener of this.#configurationListeners) listener(event);
  }
}

export const workspace = new FakeWorkspace();

export default {
  commands,
  ConfigurationTarget,
  debug,
  EventEmitter,
  FileSystemError,
  FileType,
  Position,
  Range,
  RelativePattern,
  Uri,
  ViewColumn,
  window,
  workspace
};
