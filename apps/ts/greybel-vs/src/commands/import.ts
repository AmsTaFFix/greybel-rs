import { Import } from 'greybel-builder';
import vscode, { Uri } from 'vscode';

import { BuildFailureReporter } from '../builder/error-message';
import type { BuilderTaskRunner } from '../builder/task-runner';
import type { JobList } from '../jobs/job-list';
import { Feature } from '../feature';
import { IngameDirectoryPicker } from '../workspace/ingame-directory-picker';
import type { ProjectReader } from '../project/reader';
import { Configuration } from '../settings/configuration';

export class ImportCommand extends Feature {
  readonly #projects: ProjectReader;
  readonly #tasks: BuilderTaskRunner;
  readonly #jobs: JobList;
  readonly #failureReporter = new BuildFailureReporter();

  constructor(tasks: BuilderTaskRunner, projects: ProjectReader, jobs: JobList) {
    super();
    this.#projects = projects;
    this.#tasks = tasks;
    this.#jobs = jobs;

    this.register(vscode.commands.registerCommand('greybel.import', (uri?: Uri) => this.#import(uri)));
  }

  async #import(uri: Uri | undefined = vscode.window.activeTextEditor?.document?.uri): Promise<void> {
    if (!uri) {
      vscode.window.showErrorMessage('Choose a file or a folder to import.');

      return;
    }

    const { root, files } = await this.#collectFiles(uri);

    if (files.length === 0) {
      vscode.window.showInformationMessage('No files found to import.');

      return;
    }

    const config = new Configuration();

    try {
      const project = await this.#projects.read(files[0]!);
      const picker = new IngameDirectoryPicker(config);
      const ingameDirectory = (await picker.resolveDirectory(project.manifest.build.ingameDirectory)).path;
      const message = new Import({
        root: root.toString(),
        files: files.map((file) => file.toString()),
        ingameDirectory,
        port: config.getSettings().createIngame.port
      });
      const count = await this.#jobs.run(
        {
          kind: 'import',
          title: `Importing ${files.length} ${files.length === 1 ? 'file' : 'files'} into Grey Hack at ${ingameDirectory}`,
          group: BuildFailureReporter.JOB_GROUP,
          notification: true,
          details: [
            { label: 'Files', value: files.map((file) => vscode.workspace.asRelativePath(file)).join(', ') },
            { label: 'In-game folder', value: ingameDirectory }
          ],
          describeFailure: (error) => this.#failureReporter.describe(error)
        },
        (control) => this.#tasks.import(message, control)
      );

      vscode.window.showInformationMessage(`Imported ${count} ${count === 1 ? 'file' : 'files'} into Grey Hack.`);
    } catch (error) {
      this.#failureReporter.show("Couldn't import", error);
    }
  }

  async #collectFiles(uri: Uri): Promise<{ root: Uri; files: Uri[] }> {
    const stat = await vscode.workspace.fs.stat(uri);

    if (stat.type === vscode.FileType.Directory) {
      return { root: uri, files: await vscode.workspace.findFiles(new vscode.RelativePattern(uri, '**/*')) };
    }

    return { root: Uri.joinPath(uri, '..'), files: stat.type === vscode.FileType.File ? [uri] : [] };
  }
}
