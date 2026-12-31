import { DEFAULT_PATH, MANIFEST_PATH, ProjectContent } from './project/content.js';
import type { ProjectEvent } from './project/event.js';
import { BaseManifest } from 'greybel-project';
import type { PathResolver } from './project/paths.js';

export class ProjectFileManager {
  readonly paths: PathResolver;
  readonly #files: Map<string, string>;
  readonly #listeners = new Set<(event: ProjectEvent) => void>();

  #entry: string;

  constructor(content: ProjectContent, paths: PathResolver) {
    this.paths = paths;
    this.#files = new Map(content.files);
    for (const [path, code] of this.#files) if (paths.isManifest(path)) paths.updateAssetPatterns(path, code);
    if (this.scripts.length === 0) this.#files.set(DEFAULT_PATH, '');
    this.#entry = this.scripts.includes(content.entry) ? content.entry : this.scripts[0]!;
  }

  get entry(): string {
    return this.#entry;
  }

  get filePaths(): string[] {
    return [...this.#files.keys()].sort((left, right) => left.localeCompare(right));
  }

  get scripts(): string[] {
    return this.filePaths.filter((path) => path !== MANIFEST_PATH);
  }

  get content(): ProjectContent {
    return new ProjectContent(this.#entry, new Map(this.#files));
  }

  get documents(): Map<string, string> {
    return new Map([...this.#files].map(([path, code]): [string, string] => [this.paths.resolveUri(path), code]));
  }

  has(path: string): boolean {
    return this.#files.has(path);
  }

  read(path: string): string | undefined {
    return this.#files.get(path);
  }

  subscribe(listener: (event: ProjectEvent) => void): () => void {
    this.#listeners.add(listener);

    return () => this.#listeners.delete(listener);
  }

  write(path: string, code: string): void {
    if (!this.#files.has(path)) return;
    this.#files.set(path, code);
    if (this.paths.isManifest(path)) this.paths.updateAssetPatterns(path, code);
    this.#notify({ kind: 'edit', path });
  }

  createManifestText(): string {
    return new BaseManifest([this.#entry]).getText();
  }

  create(path: string, code = path === MANIFEST_PATH ? this.createManifestText() : ''): string | undefined {
    const problem = this.#findNewPathProblem(path);

    if (problem !== undefined) return problem;
    this.#files.set(path, code);
    if (this.paths.isManifest(path)) this.paths.updateAssetPatterns(path, code);
    this.#notify({ kind: 'files', changes: [{ path, kind: 'creation' }] });

    return undefined;
  }

  rename(oldPath: string, newPath: string): string | undefined {
    const code = this.#files.get(oldPath);

    if (code === undefined) return `There is no file ${oldPath}.`;
    if (oldPath === newPath) return undefined;
    if (oldPath === MANIFEST_PATH) return `${MANIFEST_PATH} contains the project's settings and cannot be renamed.`;
    if (newPath === MANIFEST_PATH) return `${MANIFEST_PATH} is the name of the project's settings file.`;

    const problem = this.#findNewPathProblem(newPath);

    if (problem !== undefined) return problem;
    this.#files.delete(oldPath);
    this.#files.set(newPath, code);
    if (this.paths.isManifest(oldPath)) this.paths.updateAssetPatterns(oldPath, undefined);
    if (this.paths.isManifest(newPath)) this.paths.updateAssetPatterns(newPath, code);
    if (this.#entry === oldPath) this.#entry = newPath;
    this.#notify({
      kind: 'files',
      changes: [
        { path: oldPath, kind: 'deletion' },
        { path: newPath, kind: 'creation' }
      ]
    });
    this.#notify({ kind: 'rename', oldPath, newPath });

    return undefined;
  }

  delete(path: string): string | undefined {
    if (!this.#files.has(path)) return `There is no file ${path}.`;
    if (path === MANIFEST_PATH) return `${MANIFEST_PATH} contains the project's settings and cannot be deleted.`;
    if (this.scripts.length === 1) return 'A project has at least one file.';
    this.#files.delete(path);
    if (this.paths.isManifest(path)) this.paths.updateAssetPatterns(path, undefined);
    if (this.#entry === path) this.#entry = this.scripts[0]!;
    this.#notify({ kind: 'files', changes: [{ path, kind: 'deletion' }] });

    return undefined;
  }

  setEntry(path: string): void {
    if (!this.#files.has(path) || !this.paths.isScript(path) || this.#entry === path) return;
    this.#entry = path;
    this.#notify({ kind: 'entry' });
  }

  #findNewPathProblem(path: string): string | undefined {
    const problem = this.paths.findProblem(path);

    if (problem !== undefined) return problem;
    if (this.#files.has(path)) return `There is a file ${path} already.`;

    const hasDescendantFile = [...this.#files.keys()].some((otherPath) => otherPath.startsWith(`${path}/`));
    const hasAncestorFile = [...this.#files.keys()].some((otherPath) => path.startsWith(`${otherPath}/`));

    if (hasDescendantFile || hasAncestorFile) return `${path} is both a file and a folder.`;

    return undefined;
  }

  #notify(event: ProjectEvent): void {
    for (const listener of this.#listeners) listener(event);
  }
}
