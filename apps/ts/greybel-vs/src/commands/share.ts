import { EditorService, Workspace } from 'greybel-editor-service-client';
import { EDITOR_SITE } from 'greybel-endpoints';
import vscode, { Uri } from 'vscode';

import { Feature } from '../feature';
import { ProjectFailureReporter } from '../project/failure-reporter';
import type { ProjectReader } from '../project/reader';
import { UriPath } from '../uri-path';

const MANIFEST_NAME = 'greybel.json';
const OPEN_LINK = 'Open link';

export class ShareCommand extends Feature {
  readonly #projects: ProjectReader;
  readonly #service = new EditorService(process.env.EDITOR_SERVICE_URL ?? '');

  constructor(projects: ProjectReader) {
    super();
    this.#projects = projects;
    this.register(vscode.commands.registerCommand('greybel.share', (uri?: Uri) => this.#share(uri)));
  }

  async #share(documentUri: Uri | undefined = vscode.window.activeTextEditor?.document?.uri): Promise<void> {
    if (documentUri === undefined) return;

    try {
      const workspace = await this.#createWorkspace(documentUri);
      const response = await this.#service.saveWorkspace(workspace);
      const link = `${EDITOR_SITE}?id=${response.id}`;
      const count = Object.keys(workspace.files).length;

      await vscode.env.clipboard.writeText(link);

      const choice = await vscode.window.showInformationMessage(
        `Editor link for ${count} ${count === 1 ? 'file' : 'files'} created and copied to the clipboard.`,
        { modal: false },
        OPEN_LINK
      );

      if (choice === OPEN_LINK) await vscode.env.openExternal(Uri.parse(link));
    } catch (error: unknown) {
      ProjectFailureReporter.show("Couldn't share the file", error);
    }
  }

  async #createWorkspace(document: Uri): Promise<Workspace> {
    const project = await this.#projects.read(document);
    const scripts = [document, ...(await this.#projects.getImports(document))];
    const manifest = project.root === undefined ? undefined : Uri.joinPath(Uri.from(project.root), MANIFEST_NAME);
    const base = SharePath.findBase(
      [...scripts, ...(manifest === undefined ? [] : [manifest])],
      Uri.from(project.folder)
    );
    const files: Record<string, string> = {};

    for (const script of scripts) {
      files[SharePath.getRelativePath(base, script)] = (await vscode.workspace.openTextDocument(script)).getText();
    }

    if (manifest !== undefined) {
      files[SharePath.getRelativePath(base, manifest)] = new TextDecoder().decode(
        await vscode.workspace.fs.readFile(manifest)
      );
    }

    return new Workspace({ entry: SharePath.getRelativePath(base, document), files });
  }
}

export class SharePath {
  static findBase(uris: readonly Uri[], folder: Uri): Uri {
    const folderPath = UriPath.get(folder).replace(/\/$/, '');

    if (uris.every((uri) => UriPath.get(uri).startsWith(`${folderPath}/`))) return folder;

    const folders = uris.map((uri) => UriPath.get(uri).split('/').slice(0, -1));
    const commonSegments = folders.reduce((prefix, segments) => {
      let length = 0;

      while (length < prefix.length && prefix[length] === segments[length]) length++;

      return prefix.slice(0, length);
    });
    const path = commonSegments.join('/');

    if (!path) throw new Error("Can't share files that have no common folder.");

    return uris[0]!.with({ path });
  }

  static getRelativePath(base: Uri, uri: Uri): string {
    const basePath = UriPath.get(base);
    const prefix = basePath.endsWith('/') ? basePath : `${basePath}/`;

    if (!UriPath.get(uri).startsWith(prefix)) {
      throw new Error("Can't share a file outside the common folder.");
    }

    return uri.path.slice(prefix.length);
  }
}
