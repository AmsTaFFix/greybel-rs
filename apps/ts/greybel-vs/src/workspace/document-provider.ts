import { EditorRouter, type FindFiles, type ReadBinaryFile, type ReadFile } from 'greybel-documents-host-provider';
import { crlf, LF } from 'crlf-normalize';
import { FileType, RelativePattern, Uri, workspace } from 'vscode';

export class WorkspaceDocumentProvider extends EditorRouter {
  /** Folders per `findFiles`: each call starts one search process with a glob that names all of them. */
  static readonly FOLDER_SEARCH_LIMIT = 50;

  async readText(uri: Uri): Promise<string | null> {
    try {
      return crlf(new TextDecoder().decode(await workspace.fs.readFile(uri)), LF);
    } catch {
      return null;
    }
  }

  async findFiles(include: string, exclude?: string, folder?: string): Promise<string[]> {
    const base = folder === undefined ? undefined : Uri.parse(folder);
    const uris =
      base === undefined
        ? await workspace.findFiles(include, exclude)
        : await workspace.findFiles(
            new RelativePattern(base, include),
            exclude === undefined ? undefined : new RelativePattern(base, exclude)
          );

    return uris.map((uri) => uri.toString());
  }

  /**
   * Searches the folders among `uris` for `include`; files, missing paths and paths outside the workspace folders are
   * skipped. `include` is relative to each folder and `exclude` to its workspace folder.
   */
  async findFolderFiles(uris: readonly string[], include: string, exclude?: string): Promise<string[]> {
    const folders = await this.#selectFolders(uris.map((uri) => Uri.parse(uri)));
    const groups = new Map<string, { readonly base: Uri; readonly paths: string[] }>();

    for (const folder of folders) {
      const workspaceFolder = workspace.getWorkspaceFolder(folder);

      if (workspaceFolder === undefined) continue;

      const base = workspaceFolder.uri;
      const group = groups.get(base.toString()) ?? { base, paths: [] };

      group.paths.push(workspace.asRelativePath(folder, false));
      groups.set(base.toString(), group);
    }

    const files: string[] = [];

    for (const { base, paths } of groups.values()) {
      for (let index = 0; index < paths.length; index += WorkspaceDocumentProvider.FOLDER_SEARCH_LIMIT) {
        const glob = WorkspaceDocumentProvider.#createFolderGlob(
          paths.slice(index, index + WorkspaceDocumentProvider.FOLDER_SEARCH_LIMIT),
          include
        );
        const fileUris = await workspace.findFiles(new RelativePattern(base, glob), exclude);

        files.push(...fileUris.map((uri) => uri.toString()));
      }
    }

    return files;
  }

  override handleReadFile(message: ReadFile): Promise<string | null> {
    return this.readText(Uri.parse(message.uri));
  }

  override async handleReadBinaryFile(message: ReadBinaryFile): Promise<Uint8Array | null> {
    try {
      return await workspace.fs.readFile(Uri.parse(message.uri));
    } catch {
      return null;
    }
  }

  override handleFindFiles(message: FindFiles): Promise<string[]> {
    return this.findFiles(message.include, message.exclude ?? undefined, message.folder ?? undefined);
  }

  async #selectFolders(uris: readonly Uri[]): Promise<Uri[]> {
    const types = await Promise.all(
      uris.map(async (uri) => {
        try {
          return (await workspace.fs.stat(uri)).type;
        } catch {
          return FileType.Unknown;
        }
      })
    );

    return uris.filter((_, index) => (types[index]! & FileType.Directory) !== 0);
  }

  static #createFolderGlob(paths: readonly string[], include: string): string {
    const globs = paths.map((path) => path.replace(/[*?[\]{},]/g, '[$&]'));

    if (globs.length === 1) return `${globs[0]}/${include}`;

    return `{${globs.join(',')}}/${include}`;
  }
}
