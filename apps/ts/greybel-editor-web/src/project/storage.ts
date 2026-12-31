import { EditorService, Workspace } from 'greybel-editor-service-client';

import { ProjectContent } from './content.js';

/** greybel-js's storage key. */
const LEGACY_STORAGE_KEY = 'ide-content';
const STORAGE_KEY = 'greybel-editor-project';
/** Same parameter as greybel-js links. */
const CODE_PARAMETER = 'c';
const ID_PARAMETER = 'id';
const DEFAULT_CODE = 'print("Hello world")';

export class ProjectStorage {
  readonly #location: Location;
  readonly #storage: Storage;
  readonly #service: EditorService | undefined;

  constructor(location: Location, storage: Storage, serviceUrl: string | undefined) {
    this.#location = location;
    this.#storage = storage;
    this.#service = serviceUrl === undefined ? undefined : new EditorService(serviceUrl);
  }

  get canSave(): boolean {
    return this.#service !== undefined;
  }

  createStarterProject(): ProjectContent {
    return ProjectContent.decode(DEFAULT_CODE);
  }

  clear(): void {
    this.#storage.removeItem(STORAGE_KEY);
    this.#storage.removeItem(LEGACY_STORAGE_KEY);
  }

  async loadInitialProject(): Promise<ProjectContent> {
    const parameters = new URLSearchParams(this.#location.search);
    const id = parameters.get(ID_PARAMETER);

    if (id !== null && this.#service !== undefined) {
      try {
        const content = await this.#loadWorkspace(this.#service, id);

        if (content !== undefined) return content;
      } catch (error) {
        console.error('greybel-editor-web: the saved project', error);
      }
    }

    const text =
      this.#readSharedText(parameters) ??
      this.#storage.getItem(STORAGE_KEY) ??
      this.#storage.getItem(LEGACY_STORAGE_KEY) ??
      DEFAULT_CODE;

    return ProjectContent.decode(text);
  }

  store(content: ProjectContent): void {
    try {
      this.#storage.setItem(STORAGE_KEY, content.encode());
    } catch (error) {
      if (!(error instanceof DOMException && error.name === 'QuotaExceededError')) throw error;
      console.warn('greybel-editor-web: the project is too large for local storage');
    }
  }

  get hasProjectLink(): boolean {
    const parameters = new URLSearchParams(this.#location.search);

    return parameters.has(CODE_PARAMETER) || parameters.has(ID_PARAMETER);
  }

  unlink(): void {
    const url = new URL(this.#location.href);

    url.searchParams.delete(CODE_PARAMETER);
    url.searchParams.delete(ID_PARAMETER);
    history.replaceState(history.state, '', url);
  }

  /** greybel-js link format. */
  createShareLink(content: ProjectContent): string {
    const url = new URL(this.#location.href);

    url.search = '';
    url.searchParams.set(CODE_PARAMETER, btoa(encodeURIComponent(content.encode())));

    return url.toString();
  }

  async save(content: ProjectContent): Promise<string> {
    if (this.#service === undefined) throw new Error('The page has no editor service to save code to.');

    const workspace = new Workspace({ entry: content.entry, files: Object.fromEntries(content.files) });
    let id: string;

    try {
      id = (await this.#service.saveWorkspace(workspace)).id;
    } catch (error) {
      throw new Error(`The editor service didn't save the project: ${error instanceof Error ? error.message : error}`);
    }

    const url = new URL(this.#location.href);

    url.search = '';
    url.searchParams.set(ID_PARAMETER, id);
    history.replaceState(null, '', url);

    return url.toString();
  }

  async #loadWorkspace(service: EditorService, id: string): Promise<ProjectContent | undefined> {
    const workspace = await service.findWorkspace(id);
    const files = new Map(Object.entries(workspace.files));

    return files.has(workspace.entry) ? new ProjectContent(workspace.entry, files) : undefined;
  }

  #readSharedText(parameters: URLSearchParams): string | undefined {
    const parameter = parameters.get(CODE_PARAMETER);

    if (parameter === null) return undefined;

    try {
      return decodeURIComponent(atob(parameter));
    } catch (error) {
      console.error('greybel-editor-web: the shared project', error);

      return undefined;
    }
  }
}
