import * as assert from 'assert';
import type { FileSystem } from 'vscode';

import { AtomicFile } from '../../src/workspace/atomic-file';
import { FileType, Uri } from './support/vscode';

const FILE = new Uri('/project/greybel.json');
const OLD = '{ "entries": ["main.src"] }';
const NEW = '{\n  "entries": ["main.src"],\n  "run": { "seed": "test" }\n}\n';

class FakeFileSystem {
  readonly files = new Map<string, string>();
  readonly links = new Set<string>();
  readonly fileSnapshots: (string | undefined)[] = [];
  readonly renameSources: string[] = [];
  canRename = true;

  async writeFile(uri: Uri, content: Uint8Array): Promise<void> {
    this.files.set(uri.path, '');
    this.#recordFileSnapshot();
    this.files.set(uri.path, new TextDecoder().decode(content));
    this.#recordFileSnapshot();
  }

  async rename(source: Uri, target: Uri, options: { readonly overwrite: boolean }): Promise<void> {
    if (!this.canRename) throw new Error('rename is unavailable');
    if (!options.overwrite && this.files.has(target.path)) throw new Error('the target exists');

    this.files.set(target.path, this.files.get(source.path)!);
    this.files.delete(source.path);
    this.links.delete(target.path);
    this.renameSources.push(source.path);
    this.#recordFileSnapshot();
  }

  async delete(uri: Uri): Promise<void> {
    if (!this.files.delete(uri.path)) throw new Error('no file');
  }

  async stat(uri: Uri): Promise<{ readonly type: FileType }> {
    if (!this.files.has(uri.path)) throw new Error('no file');

    return { type: this.links.has(uri.path) ? FileType.File | FileType.SymbolicLink : FileType.File };
  }

  #recordFileSnapshot(): void {
    this.fileSnapshots.push(this.files.get(FILE.path));
  }
}

describe('AtomicFile', function () {
  const write = (fs: FakeFileSystem) =>
    new AtomicFile(fs as unknown as FileSystem).write(FILE as never, new TextEncoder().encode(NEW));

  it('should replace a file by renaming a draft from its folder, so a reader never sees a partial text', async function () {
    const fs = new FakeFileSystem();

    fs.files.set(FILE.path, OLD);
    await write(fs);

    assert.deepStrictEqual([...new Set(fs.fileSnapshots)], [OLD, NEW]);
    assert.deepStrictEqual([...fs.files.keys()], [FILE.path]);
    assert.match(fs.renameSources.join('\n'), /^\/project\/\.greybel\.json\.[\w-]+\.draft$/);
  });

  it('should create a missing file the same way', async function () {
    const fs = new FakeFileSystem();

    await write(fs);

    assert.deepStrictEqual([...new Set(fs.fileSnapshots)], [undefined, NEW]);
    assert.deepStrictEqual([...fs.files.keys()], [FILE.path]);
  });

  it('should preserve a symbolic link by writing in place', async function () {
    const fs = new FakeFileSystem();

    fs.files.set(FILE.path, OLD);
    fs.links.add(FILE.path);
    await write(fs);

    assert.strictEqual(fs.files.get(FILE.path), NEW);
    assert.ok(fs.links.has(FILE.path));
    assert.deepStrictEqual([...fs.files.keys()], [FILE.path]);
  });

  it('should write in place and delete the draft on a file system without rename', async function () {
    const fs = new FakeFileSystem();

    fs.files.set(FILE.path, OLD);
    fs.canRename = false;
    await write(fs);

    assert.strictEqual(fs.files.get(FILE.path), NEW);
    assert.deepStrictEqual([...fs.files.keys()], [FILE.path]);
  });
});
