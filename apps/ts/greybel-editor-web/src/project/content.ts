import { ProjectDocumentText } from 'greybel-editor-service-client';
import { ManifestText } from 'greybel-project';

export const DEFAULT_PATH = 'main.src';

export const MANIFEST_PATH = 'greybel.json';

/** A single `main.src` is stored as raw code, as greybel-js does; other projects as JSON. */
export class ProjectContent {
  readonly entry: string;
  readonly files: ReadonlyMap<string, string>;

  constructor(entry: string, files: ReadonlyMap<string, string>) {
    this.entry = entry;
    this.files = files;
  }

  static decode(text: string): ProjectContent {
    const document = ProjectDocumentText.read(text);

    return document === undefined
      ? new ProjectContent(DEFAULT_PATH, new Map([[DEFAULT_PATH, text]]))
      : new ProjectContent(document.entry, new Map(Object.entries(document.files)));
  }

  static createFromFolder(files: ReadonlyMap<string, string>): ProjectContent {
    const scripts = [...files.keys()].filter((path) => path !== MANIFEST_PATH).sort();
    const entry = [ProjectContent.#readManifestEntry(files.get(MANIFEST_PATH)), DEFAULT_PATH, scripts[0]].find(
      (path) => path !== undefined && files.has(path) && path !== MANIFEST_PATH
    );

    return new ProjectContent(entry ?? DEFAULT_PATH, files);
  }

  get isSingleFile(): boolean {
    return this.files.size === 1 && this.entry === DEFAULT_PATH && this.files.has(DEFAULT_PATH);
  }

  encode(): string {
    if (this.isSingleFile) return this.files.get(DEFAULT_PATH) ?? '';

    return ProjectDocumentText.write(this.entry, Object.fromEntries(this.files));
  }

  static #readManifestEntry(text: string | undefined): string | undefined {
    if (text === undefined) return undefined;

    try {
      return new ManifestText(text).read().entries[0]?.replace(/^\.?\//, '');
    } catch {
      return undefined;
    }
  }
}
