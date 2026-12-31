import { Project } from 'greybel-project';
import vscode, { ConfigurationTarget, Uri, type WorkspaceFolder } from 'vscode';

import { Feature } from '../feature';
import { ProjectFailureReporter } from '../project/failure-reporter';
import type { ProjectReader } from '../project/reader';
import { type LaunchConfiguration, LaunchConfigurationGenerator } from './launch-configuration-generator';

const FAILURE_PREFIX = "Couldn't create launch configurations";
const CREATE_MANIFEST = 'Create greybel.json';

export class LaunchConfigurationCommand extends Feature implements vscode.DebugConfigurationProvider {
  static readonly COMMAND = 'greybel.createLaunchConfigurations';

  readonly #projects: ProjectReader;

  constructor(projects: ProjectReader) {
    super();
    this.#projects = projects;
    this.register(
      vscode.commands.registerCommand(LaunchConfigurationCommand.COMMAND, (uri?: Uri) => this.create(uri)),
      vscode.debug.registerDebugConfigurationProvider(LaunchConfigurationGenerator.TYPE, this)
    );
  }

  async provideDebugConfigurations(folder: WorkspaceFolder | undefined): Promise<LaunchConfiguration[]> {
    if (folder === undefined) return [];

    try {
      const project = await this.#projects.readWithProfile(LaunchConfigurationCommand.#findSource(folder), undefined);

      return project.root === undefined ? [] : LaunchConfigurationGenerator.create(project, folder);
    } catch (error) {
      ProjectFailureReporter.show(FAILURE_PREFIX, error);

      return [];
    }
  }

  async create(uri: Uri | undefined): Promise<void> {
    const folder =
      uri === undefined ? await LaunchConfigurationCommand.#pickFolder() : vscode.workspace.getWorkspaceFolder(uri);

    if (folder === undefined) {
      void vscode.window.showErrorMessage(`${FAILURE_PREFIX}: open a folder for its launch.json.`);

      return;
    }

    let project: Project;

    try {
      project = await this.#projects.readWithProfile(uri ?? LaunchConfigurationCommand.#findSource(folder), undefined);
    } catch (error) {
      ProjectFailureReporter.show(FAILURE_PREFIX, error);

      return;
    }

    if (project.root === undefined) {
      void vscode.window
        .showWarningMessage(`${FAILURE_PREFIX}: the project has no ${Project.FILE_NAME}.`, CREATE_MANIFEST)
        .then((selection) => {
          if (selection !== CREATE_MANIFEST) return;

          void vscode.commands.executeCommand('greybel.createManifest', folder.uri);
        });

      return;
    }

    const configurations = LaunchConfigurationGenerator.create(project, folder);

    if (configurations.length === 0) {
      void vscode.window.showWarningMessage(`${FAILURE_PREFIX}: ${Project.FILE_NAME} lists no entries.`);

      return;
    }

    const additionCount = await LaunchConfigurationCommand.#write(folder, configurations);

    if (additionCount === 0)
      void vscode.window.showInformationMessage('launch.json has a configuration for each entry.');

    await vscode.window.showTextDocument(Uri.joinPath(folder.uri, '.vscode', 'launch.json'));
  }

  static async #write(folder: WorkspaceFolder, configurations: readonly LaunchConfiguration[]): Promise<number> {
    const launch = vscode.workspace.getConfiguration('launch', folder.uri);
    const value = LaunchConfigurationCommand.#readFolderValue(launch, 'configurations');
    const current: unknown[] = Array.isArray(value) ? value : [];
    const additions = LaunchConfigurationGenerator.selectNew(current, configurations);

    if (additions.length === 0) return 0;

    if (LaunchConfigurationCommand.#readFolderValue(launch, 'version') === undefined) {
      await launch.update('version', LaunchConfigurationGenerator.VERSION, ConfigurationTarget.WorkspaceFolder);
    }

    await launch.update('configurations', [...current, ...additions], ConfigurationTarget.WorkspaceFolder);

    return additions.length;
  }

  /** In a single-folder workspace, the folder's `launch.json` is the workspace's. */
  static #readFolderValue(launch: vscode.WorkspaceConfiguration, key: string): unknown {
    const inspection = launch.inspect(key);

    return (
      inspection?.workspaceFolderValue ??
      (vscode.workspace.workspaceFile === undefined ? inspection?.workspaceValue : undefined)
    );
  }

  static #findSource(folder: WorkspaceFolder): Uri {
    const document = vscode.window.activeTextEditor?.document.uri;

    if (
      document !== undefined &&
      vscode.workspace.getWorkspaceFolder(document)?.uri.toString() === folder.uri.toString()
    )
      return document;

    return Uri.joinPath(folder.uri, Project.FILE_NAME);
  }

  static async #pickFolder(): Promise<WorkspaceFolder | undefined> {
    const document = vscode.window.activeTextEditor?.document.uri;
    const folder = document === undefined ? undefined : vscode.workspace.getWorkspaceFolder(document);
    const folders = vscode.workspace.workspaceFolders ?? [];

    if (folder !== undefined) return folder;
    if (folders.length < 2) return folders[0];

    return vscode.window.showWorkspaceFolderPick({ placeHolder: 'The folder of the launch.json' });
  }
}
