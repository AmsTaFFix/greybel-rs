import { Project } from 'greybel-project';
import vscode, { Uri } from 'vscode';
import { URI, Utils } from 'vscode-uri';

import { BuildFailureReporter } from '../builder/error-message';
import type { BuilderTaskRunner } from '../builder/task-runner';
import type { BuildRerun, JobDetail } from '../jobs/job';
import type { JobList } from '../jobs/job-list';
import { Feature } from '../feature';
import { IngameDirectoryPicker } from '../workspace/ingame-directory-picker';
import { ReadRetry } from '../workspace/read-retry';
import { Watcher } from '../workspace/watcher';
import { DistinctFailureReporter } from '../project/failure-reporter';
import type { ProjectReader } from '../project/reader';
import { Configuration } from '../settings/configuration';
import { UriPath } from '../uri-path';

export class BuildCommand extends Feature {
  static readonly #FAILURE_PREFIX = "Couldn't build";

  readonly #projects: ProjectReader;
  readonly #tasks: BuilderTaskRunner;
  readonly #jobs: JobList;
  readonly #failureReporter = new BuildFailureReporter();
  readonly #watchFailureReporter = new DistinctFailureReporter('Watch build skipped');
  readonly #readRetry = new ReadRetry();

  constructor(tasks: BuilderTaskRunner, projects: ProjectReader, jobs: JobList) {
    super();
    this.#projects = projects;
    this.#tasks = tasks;
    this.#jobs = jobs;

    this.register(
      vscode.commands.registerCommand('greybel.buildFileFromContext', (uri?: Uri) => this.#buildFileFromContext(uri)),
      vscode.commands.registerCommand('greybel.buildRootFile', (uri?: Uri) => this.#buildRootFile(uri)),
      vscode.commands.registerCommand('greybel.buildAgain', (request: BuildRerun) =>
        this.#build(
          request.entries.map((entry) => Uri.parse(entry)),
          request
        )
      ),
      new Watcher(
        () => this.#buildRootFile(),
        (uri) => this.#isSource(uri)
      )
    );
  }

  async #build(targets: readonly Uri[], rerun?: BuildRerun): Promise<void> {
    const target = targets[0]!;
    const documents = vscode.workspace.textDocuments.filter((document) =>
      targets.some((uri) => uri.toString() === document.uri.toString())
    );

    await Promise.all(documents.filter((document) => document.isDirty).map((document) => document.save()));
    await vscode.workspace.saveAll(false);

    const config = new Configuration(target);
    const isDeployActive = config.getSettings().createIngame.active;

    try {
      const profile = rerun === undefined ? this.#projects.getProfile(target) : rerun.profile;
      const project =
        rerun === undefined ? await this.#projects.read(target) : await this.#projects.readWithProfile(target, profile);
      const picker = new IngameDirectoryPicker(config);
      const ingameDirectory = (await picker.resolveDirectory(project.manifest.build.ingameDirectory)).path;
      const message = project.createBuild(
        targets.map((uri) => URI.from(uri)),
        {
          ingameDirectory,
          deployPort: isDeployActive ? config.getSettings().createIngame.port : undefined
        }
      );
      const name = targets.map((uri) => vscode.workspace.asRelativePath(uri)).join(', ');
      const output = Uri.from(project.getOutputFolder());
      const initialDetails: JobDetail[] = [
        { label: 'Entries', value: name },
        { label: 'Profile', value: profile ?? 'Base' },
        { label: 'Output folder', value: vscode.workspace.asRelativePath(output) }
      ];
      const result = await this.#jobs.run(
        {
          kind: 'build',
          title: isDeployActive
            ? `Building ${name} and importing it into Grey Hack at ${ingameDirectory}`
            : `Building ${name}`,
          group: BuildFailureReporter.JOB_GROUP,
          notification: isDeployActive,
          details: initialDetails,
          rerun: { kind: 'build', entries: targets.map((uri) => uri.toString()), profile },
          describeFailure: (error) => this.#failureReporter.describe(error)
        },
        async (control) => {
          const buildResult = await this.#tasks.build(message, control);
          const files = [
            ...buildResult.files,
            ...buildResult.installer,
            ...(buildResult.sourceMapIndex ? [buildResult.sourceMapIndex] : [])
          ];
          const largest = Math.max(0, ...files.map((file) => file.code.length));
          const splitParts = buildResult.splitParts;

          control.describe([
            ...initialDetails,
            { label: 'Files', value: buildResult.files.map((file) => file.path).join(', ') || 'None' },
            { label: 'Largest file', value: `${largest} characters` },
            { label: 'Installer files', value: buildResult.installer.map((file) => file.path).join(', ') || 'None' },
            ...(buildResult.assets === undefined
              ? []
              : [{ label: 'Assets', value: buildResult.assets.map((file) => file.path).join(', ') || 'None' }]),
            ...(splitParts === undefined ? [] : [{ label: 'Split parts', value: String(splitParts) }])
          ]);

          return buildResult;
        }
      );

      try {
        await vscode.workspace.fs.delete(output, { recursive: true });
      } catch {}

      await vscode.workspace.fs.createDirectory(output);

      const encoder = new TextEncoder();
      const files = [
        ...result.files,
        ...result.installer,
        ...(result.sourceMapIndex ? [result.sourceMapIndex] : []),
        ...(result.assets ?? [])
      ];

      await Promise.all(
        files.map((file) => vscode.workspace.fs.writeFile(Uri.joinPath(output, file.path), encoder.encode(file.code)))
      );

      const projectFolder = Uri.from(project.folder);

      await Promise.all(
        (result.modules ?? []).map((file) =>
          vscode.workspace.fs.writeFile(Uri.joinPath(projectFolder, file.path), encoder.encode(file.code))
        )
      );

      const importNote = isDeployActive ? ` and imported into Grey Hack at ${ingameDirectory}` : '';

      vscode.window.showInformationMessage(`Build complete${importNote}. [Open output](${output.toString()}).`);
    } catch (error) {
      this.#failureReporter.show(BuildCommand.#FAILURE_PREFIX, error);
    }
  }

  async #buildRootFile(sourceUri: Uri | undefined = vscode.window.activeTextEditor?.document?.uri): Promise<void> {
    if (!sourceUri) {
      vscode.window.showErrorMessage("Open a file, or set greybel.json's entries, to build.");

      return;
    }

    let targets: Uri[];

    try {
      targets = await this.#projects.getBuildEntries(sourceUri);
    } catch (error) {
      this.#failureReporter.show(BuildCommand.#FAILURE_PREFIX, error);

      return;
    }

    await this.#build(targets);
  }

  async #isSource(uri: Uri): Promise<boolean> {
    let project: Project;

    try {
      project = await this.#readRetry.run(() => this.#projects.read(uri));
    } catch (error) {
      if (!uri.path.endsWith(`/${Project.FILE_NAME}`)) this.#watchFailureReporter.show(error);

      return false;
    }

    this.#watchFailureReporter.clear(
      project.root === undefined ? undefined : Utils.joinPath(project.root, Project.FILE_NAME).toString()
    );

    return this.#isProjectSource(project, uri);
  }

  #isProjectSource(project: Project, uri: Uri): boolean {
    const path = UriPath.get(uri);
    const outputPath = UriPath.get(project.getOutputFolder());

    return (
      project.manifest.entries.length > 0 &&
      project.manifest.extensions.some((extension) => path.endsWith(`.${extension}`)) &&
      !path.startsWith(`${outputPath}/`)
    );
  }

  async #buildFileFromContext(
    sourceUri: Uri | undefined = vscode.window.activeTextEditor?.document?.uri
  ): Promise<void> {
    if (!sourceUri) {
      vscode.window.showErrorMessage('Open a file to build.');

      return;
    }

    await this.#build([sourceUri]);
  }
}
