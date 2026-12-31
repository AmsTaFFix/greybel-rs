import { ProfileTable } from 'greybel-runtime';
import vscode from 'vscode';

import { Feature } from '../feature';
import type { JobList } from '../jobs/job-list';
import { LibraryUri } from '../language-server/library-uri';

export class ProfileLensProvider extends Feature implements vscode.CodeLensProvider {
  readonly #jobs: JobList;
  readonly #changes = new vscode.EventEmitter<void>();
  readonly #changedDocuments = new Set<string>();
  #profileId: number | undefined;

  readonly onDidChangeCodeLenses = this.#changes.event;

  constructor(jobs: JobList) {
    super();
    this.#jobs = jobs;
    this.#profileId = this.#findLatestProfile()?.id;

    this.register(
      vscode.languages.registerCodeLensProvider({ language: 'greyscript' }, this),
      this.#changes,
      jobs.onDidChange(() => this.#updateProfile()),
      vscode.workspace.onDidChangeTextDocument(({ document }) => {
        this.#changedDocuments.add(document.uri.toString());
        this.#changes.fire();
      }),
      vscode.workspace.onDidChangeConfiguration((event) => {
        if (!event.affectsConfiguration('greybel.profiler.codeLens')) return;

        this.#changes.fire();
      })
    );
  }

  provideCodeLenses(document: vscode.TextDocument): vscode.CodeLens[] {
    if (!vscode.workspace.getConfiguration('greybel', document.uri).get<boolean>('profiler.codeLens', true)) return [];
    if (this.#changedDocuments.has(document.uri.toString())) return [];

    const job = this.#findLatestProfile();

    if (job?.profile === undefined) return [];

    return job.profile.functions.flatMap((item) => {
      if (item.location === undefined) return [];

      const uri = LibraryUri.parseProtocol(item.location.uri);

      if (uri.toString() !== document.uri.toString()) return [];

      const position = new vscode.Position(
        Math.max(0, item.location.line - 1),
        Math.max(0, item.location.character - 1)
      );

      return [
        new vscode.CodeLens(new vscode.Range(position, position), {
          title: `Self ${ProfileTable.formatTime(item.selfMicroseconds)} · Calls ${item.calls}`,
          command: 'greybel.profiler.showProfile',
          arguments: [job.id]
        })
      ];
    });
  }

  #findLatestProfile() {
    return this.#jobs.records.find((record) => record.profile !== undefined);
  }

  #updateProfile(): void {
    const id = this.#findLatestProfile()?.id;

    if (id === this.#profileId) return;

    this.#profileId = id;
    this.#changedDocuments.clear();
    this.#changes.fire();
  }
}
