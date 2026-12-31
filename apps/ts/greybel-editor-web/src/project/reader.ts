import type { LSPClient } from '@codemirror/lsp-client';
import { LanguageServerSection, LanguageServerSettings, Manifest, Project } from 'greybel-project';
import { URI } from 'vscode-uri';

import type { ProjectFileManager } from '../project-file-manager.js';
import { MANIFEST_PATH } from './content.js';
import type { ProjectEvent } from './event.js';
import { ManifestProblem } from './manifest-problem.js';

const DELAY = 300;

export class ProjectReader {
  readonly firstRead: Promise<void>;

  readonly #client: LSPClient;
  readonly #files: ProjectFileManager;
  readonly #listeners = new Set<() => void>();
  readonly #unsubscribe: () => void;
  readonly #reads = new Map<string, Promise<Project>>();

  #currentProject: Project | undefined;
  #problem: ManifestProblem | undefined;
  #timer: ReturnType<typeof setTimeout> | undefined;
  #refreshGeneration = 0;

  constructor(client: LSPClient, files: ProjectFileManager) {
    this.#client = client;
    this.#files = files;
    this.#unsubscribe = files.subscribe((event) => {
      const paths = ProjectReader.#getChangedPaths(event);

      if (paths.every((path) => this.#isScript(path))) return;
      this.#reads.clear();
      if (!paths.some((path) => files.paths.isManifest(path))) return;
      clearTimeout(this.#timer);
      this.#timer = setTimeout(() => void this.#refresh(), DELAY);
    });
    this.firstRead = this.#refresh();
  }

  get currentProject(): Project | undefined {
    return this.#currentProject;
  }

  get problem(): ManifestProblem | undefined {
    return this.#problem;
  }

  subscribe(listener: () => void): () => void {
    this.#listeners.add(listener);

    return () => this.#listeners.delete(listener);
  }

  async read(path: string, profile?: string): Promise<Project> {
    try {
      return await this.#request(path, profile);
    } catch (error) {
      throw new Error(ManifestProblem.create(error, this.#files.paths).toString());
    }
  }

  close(): void {
    clearTimeout(this.#timer);
    this.#unsubscribe();
  }

  static #getChangedPaths(event: ProjectEvent): string[] {
    if (event.kind === 'edit') return [event.path];

    return event.kind === 'files' ? event.changes.map(({ path }) => path) : [];
  }

  #isScript(path: string): boolean {
    const extensions = this.#currentProject?.manifest.extensions ?? ['src', 'gs', 'ms'];

    return !this.#files.paths.isManifest(path) && extensions.some((extension) => path.endsWith(`.${extension}`));
  }

  #request(path: string, profile: string | undefined): Promise<Project> {
    const key = `${path.slice(0, path.lastIndexOf('/') + 1)}\n${profile ?? ''}`;
    const previous = this.#reads.get(key);

    if (previous !== undefined) return previous;

    const read = this.#open(path, profile);

    this.#reads.set(key, read);
    read.catch(() => this.#reads.delete(key));

    return read;
  }

  #open(path: string, profile: string | undefined): Promise<Project> {
    const paths = this.#files.paths;
    const read = (uri: URI) => {
      const file = paths.resolvePath(uri.toString());

      return Promise.resolve(file === undefined ? undefined : this.#files.read(file));
    };

    return Project.open(URI.parse(paths.resolveUri(path)), {
      folder: URI.parse(paths.rootUri),
      profile,
      fallback: new Manifest({}),
      read
    });
  }

  async #refresh(): Promise<void> {
    const generation = ++this.#refreshGeneration;

    try {
      const project = await this.#request(MANIFEST_PATH, undefined);

      if (generation !== this.#refreshGeneration) return;
      this.#currentProject = project;
      this.#problem = undefined;
      this.#client.notification('workspace/didChangeConfiguration', {
        settings: {
          [LanguageServerSection.NAME]: LanguageServerSection.createValue(
            new LanguageServerSettings({ source: project.manifest.source })
          )
        }
      });
    } catch (error) {
      if (generation !== this.#refreshGeneration) return;
      this.#problem = ManifestProblem.create(error, this.#files.paths);
    }

    for (const listener of this.#listeners) listener();
  }
}
