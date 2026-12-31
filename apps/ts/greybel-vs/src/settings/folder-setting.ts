import * as vscode from 'vscode';

export class FolderSetting {
  constructor(
    readonly sourceName: string,
    readonly folder: string,
    readonly platform: NodeJS.Platform = process.platform
  ) {}

  get isAbsolute(): boolean {
    if (this.platform !== 'win32') return this.folder.startsWith('/');

    return /^[a-zA-Z]:[\\/]/.test(this.folder) || /^[\\/]{2}[^\\/]+[\\/]+[^\\/]+/.test(this.folder);
  }

  resolve(workspaceFolder: vscode.Uri | undefined): string {
    if (this.isAbsolute) return this.#toFsPath(vscode.Uri.file(this.#toUriPath(this.folder)));

    if (this.platform === 'win32' && /^([\\/]|[a-zA-Z]:)/.test(this.folder)) {
      throw new Error(
        `${this.sourceName} is the folder "${this.folder}", which depends on the current folder of a drive; use a full path ` +
          'or one relative to the workspace folder'
      );
    }

    if (workspaceFolder === undefined) {
      throw new Error(`${this.sourceName} is the relative folder "${this.folder}", but no workspace folder is open`);
    }

    const segments = this.#toUriPath(this.folder)
      .split('/')
      .filter((segment) => segment !== '');

    return this.#toFsPath(vscode.Uri.joinPath(workspaceFolder, ...segments));
  }

  #toUriPath(path: string): string {
    return this.platform === 'win32' ? path.replace(/\\/g, '/') : path;
  }

  /** VS Code writes a lowercase drive letter where Greybel's CLI writes the system's uppercase one. */
  #toFsPath(uri: vscode.Uri): string {
    if (this.platform !== 'win32') return uri.fsPath;

    const path = uri.fsPath.replace(/\//g, '\\');

    return /^[a-z]:/.test(path) ? path[0]!.toUpperCase() + path.slice(1) : path;
  }
}
