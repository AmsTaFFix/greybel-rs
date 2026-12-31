import { describe, expect, it } from 'vitest';

import { LocalFolder } from '../src/files/local-folder.js';
import type { FolderStore } from '../src/files/folder-store.js';
import { ProjectFileManager } from '../src/project-file-manager.js';
import { PathResolver } from '../src/project/paths.js';

class SourceFileHandle {
  readonly kind = 'file' as const;
  #file: File;

  constructor(
    readonly name: string,
    text: string
  ) {
    this.#file = SourceFileHandle.createFile(name, text);
  }

  static createFile(name: string, text: string): File {
    return new File([text], name, { lastModified: 1000 });
  }

  async getFile(): Promise<File> {
    return this.#file;
  }

  rewrite(text: string): void {
    this.#file = SourceFileHandle.createFile(this.name, text);
  }
}

class SourceDirectoryHandle {
  readonly kind = 'directory' as const;
  readonly name = 'project';

  constructor(readonly files: ReadonlyMap<string, SourceFileHandle>) {}

  async *entries(): AsyncIterable<[string, FileSystemHandle]> {
    for (const [path, handle] of this.files) yield [path, handle as unknown as FileSystemHandle];
  }
}

describe('local folder changes', () => {
  it('should read two rewrites with the same modification time', async () => {
    const library = new SourceFileHandle('lib.src', 'print("old")');
    const directory = new SourceDirectoryHandle(
      new Map([
        ['main.src', new SourceFileHandle('main.src', 'import_code("lib.src")')],
        ['lib.src', library]
      ])
    );
    const paths = new PathResolver();
    const store = { put: async () => {} } as unknown as FolderStore;
    const folder = LocalFolder.restore(
      {
        handle: directory as unknown as FileSystemDirectoryHandle,
        stamps: new Map(),
        entry: 'main.src',
        files: new Map()
      },
      store,
      paths
    );
    const project = new ProjectFileManager(await folder.read(), paths);

    library.rewrite('print("first")');

    const first = await folder.findChanges(project);

    expect(first.updates.get('lib.src')).toBe('print("first")');
    project.write('lib.src', first.updates.get('lib.src')!);

    library.rewrite('print("second")');

    const second = await folder.findChanges(project);

    expect(second.updates.get('lib.src')).toBe('print("second")');
  });
});
