export class VariableFile {
  readonly #text: string;

  constructor(text: string) {
    this.#text = text;
  }

  *getAssignments(): Generator<[name: string, value: string]> {
    for (const raw of this.#text.split(/\r?\n/)) {
      const line = raw.trim();

      if (line === '' || line.startsWith('#')) continue;

      const separator = line.indexOf('=');

      if (separator === -1) continue;

      const name = line.slice(0, separator).trim();
      const value = line.slice(separator + 1);

      if (name === '' || value === '') continue;
      yield [name, value];
    }
  }

  insertInto(values: Map<string, string>): void {
    for (const [name, value] of this.getAssignments()) values.set(name, value);
  }
}
