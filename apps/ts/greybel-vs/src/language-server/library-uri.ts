import { Uri } from 'vscode';

/**
 * A Greybel library module is `greybel:scene` for the language server and the runtime, and `greybel:scene.src` in
 * VS Code: the extension makes VS Code open it as GreyScript, as it does a project file, so no extension code has to
 * change a document's language after it opens.
 */
export class LibraryUri {
  static readonly SCHEME = 'greybel';
  static readonly #EXTENSION = '.src';

  static toEditor(uri: Uri): Uri {
    if (uri.scheme !== LibraryUri.SCHEME || uri.path.endsWith(LibraryUri.#EXTENSION)) return uri;

    return uri.with({ path: uri.path + LibraryUri.#EXTENSION });
  }

  static toProtocol(uri: Uri): Uri {
    if (uri.scheme !== LibraryUri.SCHEME || !uri.path.endsWith(LibraryUri.#EXTENSION)) return uri;

    return uri.with({ path: uri.path.slice(0, -LibraryUri.#EXTENSION.length) });
  }

  static parseProtocol(value: string): Uri {
    return LibraryUri.toEditor(Uri.parse(value));
  }

  static createConverters(): { code2Protocol: (uri: Uri) => string; protocol2Code: (value: string) => Uri } {
    return {
      code2Protocol: (uri) => LibraryUri.toProtocol(uri).toString(),
      protocol2Code: (value) => LibraryUri.parseProtocol(value)
    };
  }
}
