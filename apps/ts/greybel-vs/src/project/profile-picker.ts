import { Project } from 'greybel-project';
import vscode, { StatusBarAlignment, Uri } from 'vscode';

import { Feature } from '../feature';
import { ProjectFailureReporter } from './failure-reporter';
import type { ProjectReader } from './reader';

const NO_PROFILE = 'No profile';

export class ProfilePicker extends Feature {
  readonly #projects: ProjectReader;
  readonly #item = vscode.window.createStatusBarItem('greybel.profile', StatusBarAlignment.Left);
  #showCount = 0;

  constructor(projects: ProjectReader) {
    super();
    this.#projects = projects;
    this.#item.name = 'Greybel profile';
    this.#item.command = 'greybel.selectProfile';
    this.#item.tooltip = 'The greybel.json profile used by builds and runs';

    const watcher = vscode.workspace.createFileSystemWatcher(`**/${Project.FILE_NAME}`);

    this.register(
      this.#item,
      watcher,
      watcher.onDidCreate(() => void this.#show()),
      watcher.onDidChange(() => void this.#show()),
      watcher.onDidDelete(() => void this.#show()),
      projects.onDidChangeEntries(() => void this.#show()),
      vscode.window.onDidChangeActiveTextEditor(() => void this.#show()),
      vscode.workspace.onDidChangeConfiguration((event) => {
        if (!event.affectsConfiguration('greybel.profile')) return;
        void this.#show();
      }),
      vscode.commands.registerCommand('greybel.selectProfile', (uri?: Uri) => this.#selectProfile(uri))
    );

    void this.#show();
  }

  async #show(): Promise<void> {
    const showCount = ++this.#showCount;
    const document = vscode.window.activeTextEditor?.document;

    if (document?.languageId !== 'greyscript') {
      this.#item.hide();

      return;
    }

    const profile = `$(versions) ${this.#projects.getProfile(document.uri) ?? NO_PROFILE}`;
    const entry = await this.#readEntryName(document.uri);

    if (showCount !== this.#showCount) return;

    this.#item.text = entry === undefined ? profile : `$(file-code) ${entry} · ${profile}`;
    this.#item.tooltip =
      entry === undefined
        ? 'The greybel.json profile used by builds and runs'
        : 'The entry that runs, and the greybel.json profile used by builds and runs';
    this.#item.show();
  }

  async #readEntryName(uri: Uri): Promise<string | undefined> {
    try {
      const { entries, runEntry } = await this.#projects.readEntryChoice(uri);

      if (entries.length < 2 || runEntry === undefined) return undefined;

      const { path } = Uri.parse(runEntry);

      return path.slice(path.lastIndexOf('/') + 1);
    } catch {
      return undefined;
    }
  }

  async #selectProfile(uri?: Uri): Promise<void> {
    const documentUri = uri ?? vscode.window.activeTextEditor?.document.uri;

    if (documentUri === undefined) return;

    let profiles: string[];

    try {
      profiles = await this.#projects.getProfiles(documentUri);
    } catch (error) {
      ProjectFailureReporter.show("Couldn't select a profile", error);

      return;
    }

    if (profiles.length === 0) {
      void vscode.window.showInformationMessage("The project's greybel.json has no profiles.");

      return;
    }

    const choice = await vscode.window.showQuickPick([NO_PROFILE, ...profiles], {
      placeHolder: this.#projects.getProfile(documentUri) ?? NO_PROFILE,
      title: 'Profile used by builds and runs'
    });

    if (choice === undefined) return;

    await this.#projects.writeProfile(documentUri, choice === NO_PROFILE ? undefined : choice);
  }
}
