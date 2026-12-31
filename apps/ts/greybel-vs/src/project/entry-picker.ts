import vscode, { Uri } from 'vscode';

import { Feature } from '../feature';
import type { EntryChoice } from './entry-choice';
import { ProjectFailureReporter } from './failure-reporter';
import type { ProjectReader } from './reader';

interface EntryItem extends vscode.QuickPickItem {
  readonly uri: Uri;
}

export class EntryPicker extends Feature {
  readonly #projects: ProjectReader;

  constructor(projects: ProjectReader) {
    super();
    this.#projects = projects;

    this.register(
      vscode.commands.registerCommand('greybel.selectEntry', (uri?: Uri) => this.#selectEntry(uri)),
      vscode.commands.registerCommand('greybel.selectBuildEntries', (uri?: Uri) => this.#selectBuildEntries(uri))
    );
  }

  async #selectEntry(uri: Uri | undefined = vscode.window.activeTextEditor?.document.uri): Promise<void> {
    if (uri === undefined) return;

    const entryChoice = await this.#readChoice(uri);

    if (entryChoice === undefined) return;

    const { entries, runEntry } = entryChoice;

    if (entries.length < 2) {
      EntryPicker.#showSingleEntry();

      return;
    }

    const items = EntryPicker.#createItems(entries, [runEntry]);
    const choice = await vscode.window.showQuickPick(items, {
      placeHolder: items.find((item) => item.picked)?.label,
      title: 'Entry used by Run, Debug and Import'
    });

    if (choice === undefined) return;

    await this.#projects.writeEntry(uri, choice.uri);
  }

  async #selectBuildEntries(uri: Uri | undefined = vscode.window.activeTextEditor?.document.uri): Promise<void> {
    if (uri === undefined) return;

    const entryChoice = await this.#readChoice(uri);

    if (entryChoice === undefined) return;

    const { entries, buildEntries } = entryChoice;

    if (entries.length < 2) {
      EntryPicker.#showSingleEntry();

      return;
    }

    const choice = await vscode.window.showQuickPick(EntryPicker.#createItems(entries, buildEntries), {
      canPickMany: true,
      title: 'Entries Build builds; none builds all of them'
    });

    if (choice === undefined) return;

    await this.#projects.writeBuildEntries(
      uri,
      choice.map((item) => item.uri)
    );
  }

  async #readChoice(uri: Uri): Promise<EntryChoice | undefined> {
    try {
      return await this.#projects.readEntryChoice(uri);
    } catch (error) {
      ProjectFailureReporter.show("Couldn't select an entry", error);

      return undefined;
    }
  }

  static #showSingleEntry(): void {
    void vscode.window.showInformationMessage("The project's greybel.json has no other entry.");
  }

  static #createItems(entries: readonly string[], selection: readonly (string | undefined)[]): EntryItem[] {
    return entries.map((entry) => {
      const uri = Uri.parse(entry);

      return { label: vscode.workspace.asRelativePath(uri), uri, picked: selection.includes(entry) };
    });
  }
}
