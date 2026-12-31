import { Project } from 'greybel-project';
import vscode, { type TextDocument, Uri } from 'vscode';

import type { ProjectReader } from '../../../project/reader';
import { SECTION } from '../../../settings/configuration';
import type { ProjectFile, ProjectState } from '../../messages';

export class ProjectMonitor implements vscode.Disposable {
  readonly #projects: ProjectReader;
  readonly #changes = new vscode.EventEmitter<void>();
  readonly #disposables: vscode.Disposable[];
  #source: Uri | undefined;
  #state: ProjectState | null = null;
  #readCount = 0;

  readonly onDidChange = this.#changes.event;

  constructor(projects: ProjectReader) {
    this.#projects = projects;

    const watcher = vscode.workspace.createFileSystemWatcher(`**/${Project.FILE_NAME}`);

    this.#disposables = [
      this.#changes,
      watcher,
      watcher.onDidCreate(() => void this.refresh()),
      watcher.onDidChange(() => void this.refresh()),
      watcher.onDidDelete(() => void this.refresh()),
      vscode.window.onDidChangeActiveTextEditor((editor) => {
        if (editor === undefined || !ProjectMonitor.#isSource(editor.document)) return;

        this.#source = editor.document.uri;
        void this.refresh();
      }),
      projects.onDidChangeEntries(() => void this.refresh()),
      vscode.workspace.onDidChangeConfiguration((event) => {
        if (!event.affectsConfiguration(SECTION)) return;

        void this.refresh();
      })
    ];

    const document = [vscode.window.activeTextEditor, ...vscode.window.visibleTextEditors]
      .map((editor) => editor?.document)
      .find((item) => item !== undefined && ProjectMonitor.#isSource(item));

    this.#source = document?.uri;
  }

  get state(): ProjectState | null {
    return this.#state;
  }

  get source(): Uri | undefined {
    return this.#source;
  }

  async refresh(): Promise<void> {
    const source = this.#source;
    const readCount = ++this.#readCount;

    if (source === undefined) return;

    const state = await this.#read(source);

    if (readCount !== this.#readCount) return;

    this.#state = state;
    this.#changes.fire();
  }

  dispose(): void {
    while (this.#disposables.length > 0) this.#disposables.pop()?.dispose();
  }

  async #read(source: Uri): Promise<ProjectState> {
    const profile = this.#projects.getProfile(source) ?? null;
    const profiles = await this.#projects.getProfiles(source).catch((): string[] => []);

    try {
      const project = await this.#projects.read(source);
      const { entries, runEntry, buildEntries } = this.#projects.createEntryChoice(project);

      return {
        entry: ProjectMonitor.#createFile(runEntry === undefined ? source : Uri.parse(runEntry)),
        entries: entries.map((entry) => ProjectMonitor.#createFile(Uri.parse(entry))),
        buildEntries,
        profile,
        profiles,
        manifest:
          project.root === undefined
            ? null
            : ProjectMonitor.#createFile(Uri.joinPath(Uri.from(project.root), Project.FILE_NAME)),
        failure: null
      };
    } catch (error) {
      return {
        entry: ProjectMonitor.#createFile(source),
        entries: [],
        buildEntries: [],
        profile,
        profiles,
        manifest: null,
        failure: error instanceof Error ? error.message : String(error)
      };
    }
  }

  static #isSource(document: TextDocument): boolean {
    return document.languageId === 'greyscript' || document.uri.path.endsWith(`/${Project.FILE_NAME}`);
  }

  static #createFile(uri: Uri): ProjectFile {
    return { path: vscode.workspace.asRelativePath(uri), uri: uri.toString() };
  }
}
