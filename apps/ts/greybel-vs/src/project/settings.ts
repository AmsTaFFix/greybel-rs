import { type Manifest, ManifestError, ManifestText, ProjectError, VsCodeSettingTable } from 'greybel-project';
import { isEqual, isPlainObject } from 'lodash-es';
import { JsonDecodeError, JsonReader } from '@typeport/typecast-json';
import type { JsonObject, JsonValue } from 'type-fest';
import vscode, { ConfigurationTarget, Uri, WorkspaceFolder } from 'vscode';

import { Feature } from '../feature';
import { SECTION } from '../settings/configuration';
import { BindingTable, type SettingBinding } from '../settings/binding';
import { AtomicFile } from '../workspace/atomic-file';
import { ReadRetry } from '../workspace/read-retry';
import { DistinctFailureReporter } from './failure-reporter';

export const FILE_NAME = 'greybel.json';

export class ExtensionManifest {
  readonly #bindings = new BindingTable(new VsCodeSettingTable());

  get bindings(): BindingTable {
    return this.#bindings;
  }

  read(uri: Uri | undefined): Manifest {
    const manifest = this.#bindings.readJson(vscode.workspace.getConfiguration(SECTION, uri));

    return new ManifestText(JSON.stringify(manifest)).read();
  }
}

/** `greybel.json` takes precedence over folder settings at startup. */
export class SettingsSync extends Feature {
  readonly #bindings: BindingTable;
  /** Prevents stale reads from overwriting newer writes. */
  #syncQueue: Promise<void> = Promise.resolve();
  readonly #lastManifests = new Map<string, JsonObject>();
  readonly #lastOutputTexts = new Map<string, string>();
  readonly #fileSettingValues = new Map<string, JsonValue>();

  readonly #manifest = new ExtensionManifest();
  readonly #file = new AtomicFile(vscode.workspace.fs);
  readonly #failureReporter = new DistinctFailureReporter('Settings sync skipped');
  readonly #readRetry: ReadRetry;

  constructor(readRetry: ReadRetry = new ReadRetry()) {
    super();
    this.#bindings = this.#manifest.bindings;
    this.#readRetry = readRetry;
  }

  createManifest(uri: Uri | undefined): Manifest {
    return this.#manifest.read(uri);
  }

  watch(): void {
    const watcher = vscode.workspace.createFileSystemWatcher(`**/${FILE_NAME}`);
    const onFile = (uri: Uri) => {
      const folder = vscode.workspace.getWorkspaceFolder(uri);

      if (folder === undefined || this.#getFile(folder).toString() !== uri.toString()) return;
      this.#sync(() => this.#toSettings(folder));
    };

    this.register(
      watcher,
      watcher.onDidCreate(onFile),
      watcher.onDidChange(onFile),
      watcher.onDidDelete(onFile),
      vscode.workspace.onDidChangeConfiguration((event) => {
        for (const folder of vscode.workspace.workspaceFolders ?? []) {
          const changes = this.#bindings.values.filter((binding) =>
            event.affectsConfiguration(`${SECTION}.${binding.key}`, folder.uri)
          );

          if (changes.length === 0) continue;
          this.#sync(() => this.#toFile(folder, changes));
        }
      }),
      vscode.workspace.onDidChangeWorkspaceFolders((event) =>
        event.added.forEach((folder) => this.#sync(() => this.#toSettings(folder)))
      )
    );

    for (const folder of vscode.workspace.workspaceFolders ?? []) this.#sync(() => this.#toSettings(folder));
  }

  #sync(sync: () => Promise<void>): void {
    this.#syncQueue = this.#syncQueue.then(sync).catch((error: unknown) => {
      vscode.window.showWarningMessage(`Could not sync settings with ${FILE_NAME}: ${String(error)}`);
    });
  }

  async #toSettings(folder: WorkspaceFolder): Promise<void> {
    const readResult = await this.#readManifest(folder);

    if (readResult === INVALID) return;

    const folderKey = folder.uri.toString();
    const { text } = readResult;

    // A file event of this sync's own write can arrive after the settings changed again, and would revert them.
    if (text !== undefined && text === this.#lastOutputTexts.get(folderKey)) return;
    this.#lastOutputTexts.delete(folderKey);

    const manifest = readResult.manifest ?? {};
    const previousManifest = this.#lastManifests.get(folder.uri.toString()) ?? {};
    const configuration = vscode.workspace.getConfiguration(SECTION, folder.uri);

    for (const binding of this.#bindings.values) {
      const value = binding.read(manifest);
      const setting = value === undefined ? undefined : binding.convertToSetting(value);
      const current = this.#getFolderValue(configuration, binding.key);

      if (value === undefined && (binding.read(previousManifest) === undefined || current === undefined)) continue;
      this.#fileSettingValues.set(this.#getSettingKey(folder, binding), setting ?? null);
      if (value !== undefined && this.#equals(current, setting)) continue;
      await configuration.update(binding.key, setting, ConfigurationTarget.WorkspaceFolder);
    }

    this.#lastManifests.set(folder.uri.toString(), manifest);
  }

  async #toFile(folder: WorkspaceFolder, settingChanges: readonly SettingBinding[]): Promise<void> {
    // Late change events from this sync's own updates would revert a newer file.
    const changes = settingChanges.filter((binding) => !this.#matchesFileSetting(folder, binding));

    if (changes.length === 0) return;

    for (let attempt = 1; ; attempt++) {
      const readResult = await this.#readManifest(folder);

      if (readResult === INVALID) return;

      const { text } = readResult;
      const manifest = readResult.manifest ?? {};

      if (!this.#mergeSettings(folder, changes, manifest)) {
        this.#recordFileSettingValues(folder, changes);

        return;
      }

      // Another program can write the file while this merges into it: merge into its newest text instead.
      if (attempt < WRITE_ATTEMPTS && (await this.#readText(folder)) !== text) continue;

      const newText = `${JSON.stringify(manifest, null, 2)}\n`;

      this.#lastManifests.set(folder.uri.toString(), manifest);
      this.#lastOutputTexts.set(folder.uri.toString(), newText);
      await this.#file.write(this.#getFile(folder), new TextEncoder().encode(newText));
      this.#recordFileSettingValues(folder, changes);

      return;
    }
  }

  #mergeSettings(folder: WorkspaceFolder, changes: readonly SettingBinding[], manifest: JsonObject): boolean {
    const configuration = vscode.workspace.getConfiguration(SECTION, folder.uri);
    let isChanged = false;

    for (const binding of changes) {
      const setting = this.#getFolderValue(configuration, binding.key);
      const current = binding.read(manifest);

      if (setting === undefined || setting === null) {
        isChanged = (current !== undefined && binding.delete(manifest)) || isChanged;
        continue;
      }

      // A setting can show less than the file contains, such as only the first of the entries: compare it with the
      // file as the setting shows it, so writing it back doesn't drop the other entries.
      if (current !== undefined && this.#equals(binding.convertToSetting(current), setting)) continue;

      const value = binding.convertToManifestValue(setting);

      if (this.#equals(current, value)) continue;
      binding.write(manifest, value);
      isChanged = true;
    }

    return isChanged;
  }

  #matchesFileSetting(folder: WorkspaceFolder, binding: SettingBinding): boolean {
    const value = this.#fileSettingValues.get(this.#getSettingKey(folder, binding));
    const configuration = vscode.workspace.getConfiguration(SECTION, folder.uri);

    return value !== undefined && this.#equals(this.#getFolderValue(configuration, binding.key), value);
  }

  #recordFileSettingValues(folder: WorkspaceFolder, bindings: readonly SettingBinding[]): void {
    const configuration = vscode.workspace.getConfiguration(SECTION, folder.uri);

    for (const binding of bindings) {
      this.#fileSettingValues.set(
        this.#getSettingKey(folder, binding),
        this.#getFolderValue(configuration, binding.key) ?? null
      );
    }
  }

  #getSettingKey(folder: WorkspaceFolder, binding: SettingBinding): string {
    return `${folder.uri.toString()} ${binding.key}`;
  }

  #getFile(folder: WorkspaceFolder): Uri {
    return Uri.joinPath(folder.uri, FILE_NAME);
  }

  async #readText(folder: WorkspaceFolder): Promise<string | undefined> {
    try {
      return new TextDecoder().decode(await vscode.workspace.fs.readFile(this.#getFile(folder)));
    } catch (error) {
      if (error instanceof vscode.FileSystemError && error.code === 'FileNotFound') return undefined;

      throw error;
    }
  }

  async #readManifest(folder: WorkspaceFolder): Promise<ManifestRead | typeof INVALID> {
    const file = this.#getFile(folder).toString();
    let readResult: ManifestRead;

    try {
      readResult = await this.#readRetry.run(async () => {
        const text = await this.#readText(folder);

        return { text, manifest: text === undefined ? undefined : SettingsSync.#readObject(text) };
      });
    } catch (error) {
      if (!(error instanceof JsonDecodeError)) throw error;

      const { line, column } = error.location;

      this.#failureReporter.show(new ProjectError(file, new ManifestError(error.message, line, column)));

      return INVALID;
    }

    this.#failureReporter.clear(file);

    return readResult;
  }

  static #readObject(text: string): JsonObject {
    const reader = JsonReader.parse(text);
    // `isNull` throws the syntax error at its position.
    const value: unknown = reader.isNull() ? null : JSON.parse(text);

    if (isPlainObject(value)) return value as JsonObject;

    throw reader.fail("the file isn't a JSON object");
  }

  #getFolderValue(configuration: vscode.WorkspaceConfiguration, key: string): JsonValue | undefined {
    const inspection = configuration.inspect<JsonValue>(key);

    return inspection?.workspaceFolderValue ?? inspection?.workspaceValue;
  }

  #equals(a: JsonValue | undefined, b: JsonValue | undefined): boolean {
    return isEqual(a ?? null, b ?? null);
  }
}

interface ManifestRead {
  readonly text: string | undefined;
  readonly manifest: JsonObject | undefined;
}

const INVALID = Symbol('invalid');

const WRITE_ATTEMPTS = 3;
