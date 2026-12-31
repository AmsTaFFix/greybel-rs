import picomatch from 'picomatch';

import { EditorRouter, type FindFiles, type ReadBinaryFile, type ReadFile } from '../documents.provider.generated.js';

export class MemoryEditor extends EditorRouter {
  readonly files: Map<string, string>;

  constructor(files: Iterable<readonly [string, string]> = []) {
    super();
    this.files = new Map(files);
  }

  override handleReadFile(request: ReadFile): string | null {
    return this.files.get(request.uri) ?? null;
  }

  override handleReadBinaryFile(request: ReadBinaryFile): Uint8Array | null {
    const content = this.files.get(request.uri);

    return content === undefined ? null : new TextEncoder().encode(content);
  }

  override handleFindFiles(request: FindFiles): string[] {
    const matchesInclude = picomatch(request.include);
    const matchesExclude = request.exclude == null ? () => false : picomatch(request.exclude);
    const folder = request.folder == null ? undefined : new URL(request.folder);
    const prefix = folder === undefined ? '/' : `${folder.pathname.replace(/\/+$/, '')}/`;

    return [...this.files.keys()].filter((uri) => {
      const url = new URL(uri);

      if (folder !== undefined && url.protocol !== folder.protocol) return false;
      if (!url.pathname.startsWith(prefix)) return false;

      const path = url.pathname.slice(prefix.length);

      return matchesInclude(path) && !matchesExclude(path);
    });
  }
}
