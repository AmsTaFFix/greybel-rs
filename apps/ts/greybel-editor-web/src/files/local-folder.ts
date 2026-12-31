import type { ProjectFileManager } from '../project-file-manager.js';
import { ProjectContent } from '../project/content.js';
import type { PathResolver } from '../project/paths.js';
import type { FileStamp, FolderRecord, FolderStore } from './folder-store.js';

const FOLDER_EXCLUSIONS = new Set(['node_modules']);
const MAX_FILES = 2000;
const MAX_SIZE = 32 * 1024 * 1024;

export interface SavePlan {
  readonly writes: readonly string[];
  readonly deletions: readonly string[];
  readonly conflicts: readonly string[];
}

export interface DiskChangeSet {
  readonly updates: ReadonlyMap<string, string>;
  readonly conflicts: readonly string[];
  readonly deletions: readonly string[];
}

type PermissionMode = { mode: 'read' | 'readwrite' };

/** The File System Access API members TypeScript's DOM library doesn't declare. */
interface PermissionHandle {
  queryPermission(descriptor: PermissionMode): Promise<PermissionState>;
  requestPermission(descriptor: PermissionMode): Promise<PermissionState>;
}

interface IterableDirectory {
  entries(): AsyncIterable<[string, FileSystemHandle]>;
}

interface DirectoryPicker {
  showDirectoryPicker(options: { mode: 'readwrite'; id?: string }): Promise<FileSystemDirectoryHandle>;
}

export class LocalFolder {
  readonly #handle: FileSystemDirectoryHandle;
  readonly #store: FolderStore;
  readonly #paths: PathResolver;
  #stamps: Map<string, FileStamp>;

  private constructor(
    handle: FileSystemDirectoryHandle,
    stamps: ReadonlyMap<string, FileStamp>,
    store: FolderStore,
    paths: PathResolver
  ) {
    this.#handle = handle;
    this.#stamps = new Map(stamps);
    this.#store = store;
    this.#paths = paths;
  }

  static get isAvailable(): boolean {
    return 'showDirectoryPicker' in window;
  }

  static async pick(store: FolderStore, paths: PathResolver): Promise<LocalFolder | undefined> {
    try {
      const handle = await (window as unknown as DirectoryPicker).showDirectoryPicker({
        mode: 'readwrite',
        id: 'greybel-project'
      });

      return new LocalFolder(handle, new Map(), store, paths);
    } catch (error) {
      if (error instanceof DOMException && error.name === 'AbortError') return undefined;
      throw error;
    }
  }

  static restore(record: FolderRecord, store: FolderStore, paths: PathResolver): LocalFolder {
    return new LocalFolder(record.handle, record.stamps, store, paths);
  }

  static async readFiles(files: Iterable<File>, paths: PathResolver): Promise<ProjectContent> {
    const texts = new Map<string, string>();
    const candidates = [...files]
      .map((file): [string, File] => [file.webkitRelativePath.split('/').slice(1).join('/') || file.name, file])
      .filter(([path]) => !LocalFolder.#matchesFolderExclusion(path));
    let size = 0;

    for (const [path, file] of candidates.filter(([path]) => paths.isManifest(path))) {
      paths.updateAssetPatterns(path, await file.text());
    }

    for (const [path, file] of candidates) {
      if (!paths.isProjectFile(path)) continue;
      size += file.size;
      LocalFolder.#checkLimits(texts.size + 1, size);
      texts.set(path, await file.text());
    }

    return ProjectContent.createFromFolder(texts);
  }

  get name(): string {
    return this.#handle.name;
  }

  async hasPermission(): Promise<boolean> {
    return (await (this.#handle as unknown as PermissionHandle).queryPermission({ mode: 'readwrite' })) === 'granted';
  }

  /** Browsers require a user gesture to request write access. */
  async requestPermission(): Promise<boolean> {
    if (await this.hasPermission()) return true;

    return (await (this.#handle as unknown as PermissionHandle).requestPermission({ mode: 'readwrite' })) === 'granted';
  }

  async read(): Promise<ProjectContent> {
    const files = await this.#listFiles();
    const texts = new Map<string, string>();
    let size = 0;

    this.#stamps.clear();
    for (const [path, handle] of files) {
      const file = await handle.getFile();

      size += file.size;
      LocalFolder.#checkLimits(texts.size + 1, size);

      const text = await file.text();

      texts.set(path, text);
      this.#stamps.set(path, { modificationTime: file.lastModified, hash: LocalFolder.#hash(text) });
    }

    const content = ProjectContent.createFromFolder(texts);

    await this.store(content);

    return content;
  }

  async planSave(project: ProjectFileManager): Promise<SavePlan> {
    const { files } = project.content;
    const writes = [...files]
      .filter(([path, code]) => this.#stamps.get(path)?.hash !== LocalFolder.#hash(code))
      .map(([path]) => path);
    const deletions = [...this.#stamps.keys()].filter((path) => !files.has(path));
    const conflicts: string[] = [];

    for (const path of [...writes, ...deletions]) {
      const stamp = this.#stamps.get(path);

      if (stamp === undefined) continue;

      const file = await this.#getFile(path);

      if (file === undefined || file.lastModified === stamp.modificationTime) continue;
      conflicts.push(path);
    }

    return { writes, deletions, conflicts };
  }

  async save(project: ProjectFileManager, plan: SavePlan): Promise<void> {
    for (const path of plan.writes) {
      const code = project.read(path);

      if (code === undefined) continue;

      const handle = await this.#getFileHandle(path, true);
      const writableStream = await handle!.createWritable();

      await writableStream.write(code);
      await writableStream.close();

      const file = await handle!.getFile();

      this.#stamps.set(path, { modificationTime: file.lastModified, hash: LocalFolder.#hash(code) });
    }

    for (const path of plan.deletions) {
      const segments = path.split('/');
      const folder = await this.#getFolderHandle(segments.slice(0, -1), false);

      await folder?.removeEntry(segments.at(-1)!).catch((error: unknown) => {
        if (!(error instanceof DOMException && error.name === 'NotFoundError')) throw error;
      });
      this.#stamps.delete(path);
    }

    await this.store(project.content);
  }

  async findChanges(project: ProjectFileManager): Promise<DiskChangeSet> {
    const files = await this.#listFiles();
    const updates = new Map<string, string>();
    const conflicts: string[] = [];

    for (const [path, handle] of files) {
      const stamp = this.#stamps.get(path);
      const file = await handle.getFile();

      if (stamp === undefined && project.has(path)) continue;

      const text = await file.text();
      const hash = LocalFolder.#hash(text);
      const code = project.read(path);

      if (stamp?.hash === hash) {
        this.#stamps.set(path, { modificationTime: file.lastModified, hash });
        continue;
      }

      if (stamp !== undefined && (code === undefined || LocalFolder.#hash(code) !== stamp.hash)) {
        conflicts.push(path);
        continue;
      }

      this.#stamps.set(path, { modificationTime: file.lastModified, hash });
      if (code === text) continue;
      updates.set(path, text);
    }

    const deletions = [...this.#stamps.keys()].filter((path) => !files.has(path));

    for (const path of deletions) this.#stamps.delete(path);

    return { updates, conflicts, deletions };
  }

  async store(content: ProjectContent): Promise<void> {
    await this.#store.put({ handle: this.#handle, stamps: this.#stamps, entry: content.entry, files: content.files });
  }

  async #listFiles(): Promise<Map<string, FileSystemFileHandle>> {
    const files = new Map<string, FileSystemFileHandle>();
    const folders: [string, FileSystemDirectoryHandle][] = [['', this.#handle]];

    for (let nextFolder = folders.pop(); nextFolder !== undefined; nextFolder = folders.pop()) {
      const [prefix, folder] = nextFolder;

      for await (const [name, handle] of (folder as unknown as IterableDirectory).entries()) {
        const path = `${prefix}${name}`;

        if (handle.kind === 'directory' && !LocalFolder.#matchesFolderExclusion(`${path}/`)) {
          folders.push([`${path}/`, handle as FileSystemDirectoryHandle]);
        } else if (handle.kind === 'file') {
          files.set(path, handle as FileSystemFileHandle);
        }
      }
    }

    for (const [path, handle] of [...files].filter(([path]) => this.#paths.isManifest(path))) {
      this.#paths.updateAssetPatterns(path, await (await handle.getFile()).text());
    }

    const projectFiles = new Map([...files].filter(([path]) => this.#paths.isProjectFile(path)));

    LocalFolder.#checkLimits(projectFiles.size, 0);

    return projectFiles;
  }

  async #getFile(path: string): Promise<File | undefined> {
    return (await this.#getFileHandle(path, false))?.getFile();
  }

  async #getFileHandle(path: string, create: boolean): Promise<FileSystemFileHandle | undefined> {
    const segments = path.split('/');
    const folder = await this.#getFolderHandle(segments.slice(0, -1), create);

    return folder?.getFileHandle(segments.at(-1)!, { create }).catch((error: unknown) => {
      if (error instanceof DOMException && error.name === 'NotFoundError') return undefined;
      throw error;
    });
  }

  async #getFolderHandle(segments: readonly string[], create: boolean): Promise<FileSystemDirectoryHandle | undefined> {
    let folder = this.#handle;

    for (const segment of segments) {
      try {
        folder = await folder.getDirectoryHandle(segment, { create });
      } catch (error) {
        if (error instanceof DOMException && error.name === 'NotFoundError') return undefined;
        throw error;
      }
    }

    return folder;
  }

  static #matchesFolderExclusion(path: string): boolean {
    return path
      .split('/')
      .slice(0, -1)
      .some((segment) => segment.startsWith('.') || FOLDER_EXCLUSIONS.has(segment));
  }

  static #checkLimits(count: number, size: number): void {
    if (count > MAX_FILES) throw new Error(`The folder has more than ${MAX_FILES} project files.`);
    if (size > MAX_SIZE) throw new Error(`The folder's project files have more than ${MAX_SIZE / 1024 / 1024} MB.`);
  }

  /** 32-bit FNV-1a of `text`'s UTF-16 code units. */
  static #hash(text: string): string {
    let hash = 0x811c9dc5;

    for (let index = 0; index < text.length; index++) {
      hash ^= text.charCodeAt(index);
      hash = Math.imul(hash, 0x01000193);
    }

    return (hash >>> 0).toString(16);
  }
}
