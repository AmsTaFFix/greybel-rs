import { Manifest } from './greybel.generated.js';

export class BaseManifest {
  readonly entries: readonly string[];

  /** Relative to the project folder. */
  constructor(entries: readonly string[]) {
    this.entries = entries;
  }

  /** `main` with an import extension, else the only source file; undefined when neither exists. */
  static detectEntry(files: Iterable<string>): string | undefined {
    const { extensions } = new Manifest({});
    const sources = [...files].filter((file) => {
      const dot = file.lastIndexOf('.');

      return dot > 0 && extensions.includes(file.slice(dot + 1));
    });
    const main = extensions.map((extension) => `main.${extension}`).find((name) => sources.includes(name));

    return main ?? (sources.length === 1 ? sources[0] : undefined);
  }

  /** Pretty-printed JSON ending with a line break. */
  getText(): string {
    const value = { entries: this.entries, run: { seed: new Manifest({}).run.seed } };

    return `${JSON.stringify(value, null, 2)}\n`;
  }
}
