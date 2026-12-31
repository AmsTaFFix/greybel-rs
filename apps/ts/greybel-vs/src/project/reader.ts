import { Project, ProjectError } from 'greybel-project';
import vscode, { ConfigurationTarget, Uri } from 'vscode';
import { URI } from 'vscode-uri';

import type { ProjectServer } from '../language-server/host';
import { Configuration, SECTION } from '../settings/configuration';
import type { EntryChoice } from './entry-choice';
import type { EntryStore } from './entry-store';
import type { SettingsSync } from './settings';

export class ProjectReader {
  readonly #server: Promise<ProjectServer>;
  readonly #settings: SettingsSync;
  readonly #entries: EntryStore;

  readonly onDidChangeEntries: vscode.Event<void>;

  constructor(server: Promise<ProjectServer>, settings: SettingsSync, entries: EntryStore) {
    this.#server = server;
    this.#settings = settings;
    this.#entries = entries;
    this.onDidChangeEntries = entries.onDidChange;
  }

  read(uri: Uri, manifestProfile?: string): Promise<Project> {
    return this.#open(uri, manifestProfile ?? this.getProfile(uri));
  }

  readWithProfile(uri: Uri, profile: string | undefined): Promise<Project> {
    return this.#open(uri, profile);
  }

  getProfile(uri: Uri): string | undefined {
    const { profile } = new Configuration(uri).getSettings();

    return profile === '' ? undefined : profile;
  }

  async writeProfile(uri: Uri, profile: string | undefined): Promise<void> {
    const folder = vscode.workspace.getWorkspaceFolder(uri);

    await vscode.workspace
      .getConfiguration(SECTION, uri)
      .update(
        'profile',
        profile,
        folder === undefined ? ConfigurationTarget.Global : ConfigurationTarget.WorkspaceFolder
      );
  }

  async readEntryChoice(uri: Uri): Promise<EntryChoice> {
    return this.createEntryChoice(await this.read(uri));
  }

  createEntryChoice(project: Project): EntryChoice {
    return this.#entries.readChoice(project);
  }

  async getEntry(uri: Uri): Promise<Uri> {
    const { runEntry } = await this.readEntryChoice(uri);

    return runEntry === undefined ? uri : Uri.parse(runEntry);
  }

  async writeEntry(uri: Uri, entry: Uri): Promise<void> {
    await this.#entries.write(await this.read(uri), { runEntry: entry.toString() });
  }

  async getBuildEntries(uri: Uri): Promise<Uri[]> {
    const { buildEntries } = await this.readEntryChoice(uri);

    return buildEntries.length === 0 ? [uri] : buildEntries.map((entry) => Uri.parse(entry));
  }

  async writeBuildEntries(uri: Uri, entries: readonly Uri[]): Promise<void> {
    const project = await this.read(uri);
    const choice = this.#entries.readChoice(project);

    await this.#entries.write(project, choice.createBuildRecord(entries.map((entry) => entry.toString())));
  }

  async getImports(uri: Uri): Promise<Uri[]> {
    const server = await this.#server;
    const uris = await server.sendRequest<string[]>('custom/imported-files', { uri: uri.toString() });

    return uris.map((value) => Uri.parse(value));
  }

  async getProfiles(uri: Uri): Promise<string[]> {
    return Object.keys((await this.#open(uri, undefined)).manifest.profiles);
  }

  #open(uri: Uri, profile: string | undefined): Promise<Project> {
    let fallbackManifest;

    try {
      fallbackManifest = this.#settings.createManifest(uri);
    } catch (error) {
      throw new ProjectError('the greybel settings of VS Code', error as Error);
    }

    const folder = vscode.workspace.getWorkspaceFolder(uri)?.uri ?? Uri.joinPath(uri, '..');

    return Project.open(URI.from(uri), {
      folder: URI.from(folder),
      profile,
      fallback: fallbackManifest,
      read: (file) => ProjectReader.#readText(file)
    });
  }

  static async #readText(uri: URI): Promise<string | undefined> {
    if (vscode.workspace.fs.isWritableFileSystem(uri.scheme) === undefined) return undefined;

    try {
      return new TextDecoder().decode(await vscode.workspace.fs.readFile(Uri.from(uri)));
    } catch (error) {
      if (error instanceof vscode.FileSystemError && error.code === 'FileNotFound') return undefined;

      throw error;
    }
  }
}
