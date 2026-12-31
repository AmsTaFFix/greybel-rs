import { FileType, type FileSystem, type Uri } from 'vscode';

export class AtomicFile {
  readonly #fs: FileSystem;

  constructor(fs: FileSystem) {
    this.#fs = fs;
  }

  async write(uri: Uri, content: Uint8Array): Promise<void> {
    // A rename would replace the link itself.
    if (await this.#isLink(uri)) {
      await this.#fs.writeFile(uri, content);

      return;
    }

    const draft = AtomicFile.#createDraftUri(uri);

    try {
      await this.#fs.writeFile(draft, content);
      await this.#fs.rename(draft, uri, { overwrite: true });
    } catch {
      await this.#fs.delete(draft).then(undefined, () => undefined);
      await this.#fs.writeFile(uri, content);
    }
  }

  async #isLink(uri: Uri): Promise<boolean> {
    try {
      return ((await this.#fs.stat(uri)).type & FileType.SymbolicLink) !== 0;
    } catch {
      return false;
    }
  }

  static #createDraftUri(uri: Uri): Uri {
    const slash = uri.path.lastIndexOf('/');

    return uri.with({
      path: `${uri.path.slice(0, slash + 1)}.${uri.path.slice(slash + 1)}.${crypto.randomUUID()}.draft`
    });
  }
}
