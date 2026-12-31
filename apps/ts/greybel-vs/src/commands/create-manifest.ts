import { BaseManifest } from 'greybel-project';
import vscode, { FileType, Uri, WorkspaceFolder } from 'vscode';

import { Feature } from '../feature';
import { UriPath } from '../uri-path';
import { AtomicFile } from '../workspace/atomic-file';

const FILE_NAME = 'greybel.json';
const REPLACE = 'Replace';

export class CreateManifestCommand extends Feature {
  constructor() {
    super();
    this.register(vscode.commands.registerCommand('greybel.createManifest', (uri?: Uri) => this.#create(uri)));
  }

  async #create(uri: Uri | undefined): Promise<void> {
    const folder = uri ?? (await this.#pickWorkspaceFolder())?.uri;

    if (folder === undefined) return;

    const file = Uri.joinPath(folder, FILE_NAME);

    if ((await this.#exists(file)) && !(await this.#confirmReplace(file))) {
      await vscode.window.showTextDocument(file);

      return;
    }

    const files = (await vscode.workspace.fs.readDirectory(folder))
      .filter(([, type]) => type === FileType.File)
      .map(([name]) => name);
    const entry = BaseManifest.detectEntry(files);
    const manifest = new BaseManifest(this.#findActiveEntry(folder) ?? (entry === undefined ? [] : [entry]));

    await new AtomicFile(vscode.workspace.fs).write(file, new TextEncoder().encode(manifest.getText()));
    await vscode.window.showTextDocument(file);

    if (manifest.entries.length > 0) return;

    void vscode.window.showInformationMessage(
      `Created ${FILE_NAME} without an entry: list the files to build and run in "entries".`
    );
  }

  async #pickWorkspaceFolder(): Promise<WorkspaceFolder | undefined> {
    const folders = vscode.workspace.workspaceFolders ?? [];

    if (folders.length === 0) {
      void vscode.window.showErrorMessage(`Open a folder to create its ${FILE_NAME}.`);

      return undefined;
    }

    return folders.length === 1
      ? folders[0]
      : await vscode.window.showWorkspaceFolderPick({ placeHolder: `The folder of the new ${FILE_NAME}` });
  }

  #findActiveEntry(folder: Uri): string[] | undefined {
    const document = vscode.window.activeTextEditor?.document;
    const prefix = `${UriPath.get(folder).replace(/\/$/, '')}/`;

    if (document?.languageId !== 'greyscript' || document.uri.scheme !== folder.scheme) return undefined;
    if (!UriPath.get(document.uri).startsWith(prefix)) return undefined;

    return [document.uri.path.slice(prefix.length)];
  }

  async #exists(file: Uri): Promise<boolean> {
    try {
      await vscode.workspace.fs.stat(file);

      return true;
    } catch {
      return false;
    }
  }

  async #confirmReplace(file: Uri): Promise<boolean> {
    const choice = await vscode.window.showWarningMessage(
      `${vscode.workspace.asRelativePath(file)} already exists. Replace it?`,
      { modal: true },
      REPLACE
    );

    return choice === REPLACE;
  }
}
