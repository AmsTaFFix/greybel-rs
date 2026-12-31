export interface EntryRecord {
  readonly runEntry?: string;
  /** New greybel.json entries are included in builds. */
  readonly buildExclusions?: readonly string[];
}

export class EntryChoice {
  readonly entries: readonly string[];
  readonly #record: EntryRecord;

  constructor(entries: readonly string[], record: EntryRecord = {}) {
    this.entries = entries;
    this.#record = record;
  }

  get runEntry(): string | undefined {
    const { runEntry } = this.#record;

    return runEntry !== undefined && this.entries.includes(runEntry) ? runEntry : this.entries[0];
  }

  get buildEntries(): string[] {
    const buildExclusions = this.#record.buildExclusions ?? [];
    const buildEntries = this.entries.filter((entry) => !buildExclusions.includes(entry));

    return buildEntries.length === 0 ? [...this.entries] : buildEntries;
  }

  createBuildRecord(buildEntries: readonly string[]): EntryRecord {
    return this.createRecord({ buildExclusions: this.entries.filter((entry) => !buildEntries.includes(entry)) });
  }

  createRecord(changes: EntryRecord = {}): EntryRecord {
    const { runEntry, buildExclusions = [] } = { ...this.#record, ...changes };
    const record: { runEntry?: string; buildExclusions?: string[] } = {};
    const validExclusions = buildExclusions.filter((entry) => this.entries.includes(entry));

    if (runEntry !== undefined && this.entries.includes(runEntry)) record.runEntry = runEntry;
    if (validExclusions.length > 0) record.buildExclusions = validExclusions;

    return record;
  }
}
