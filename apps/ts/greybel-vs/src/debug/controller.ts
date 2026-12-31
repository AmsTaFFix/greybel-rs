import vscode, { Uri, workspace } from 'vscode';

import { Feature } from '../feature';
import type { JobList } from '../jobs/job-list';
import type { ProgramDispatcher } from '../daemon/dispatcher';
import type { Preview } from '../preview/panel';
import { ProjectFailureReporter } from '../project/failure-reporter';
import type { ProjectReader } from '../project/reader';
import type { RunWindowFactory } from '../script-window/run-window-manager';
import { Configuration } from '../settings/configuration';
import { Environment } from '../settings/greybel-vs.generated';
import type { HookVersionWarning } from '../setup/hook-version-warning';
import { RuntimeDebugSession, parseUri, readManifestProfile } from './session';

export class DebugController extends Feature {
  readonly #projects: ProjectReader;

  constructor(
    dispatcher: ProgramDispatcher,
    projects: ProjectReader,
    preview: Preview,
    warning: HookVersionWarning,
    jobs: JobList,
    windows: RunWindowFactory
  ) {
    super();
    this.#projects = projects;

    this.register(
      vscode.commands.registerCommand('greybel.debug.runFileFromContext', (uri?: Uri) => this.#runFileFromContext(uri)),
      vscode.commands.registerCommand('greybel.debug.debugFileFromContext', (uri?: Uri) =>
        this.#debugFileFromContext(uri)
      ),
      vscode.commands.registerCommand('greybel.debug.runRootFile', (uri?: Uri) => this.#runRootFile(uri)),
      vscode.commands.registerCommand('greybel.debug.debugRootFile', (uri?: Uri) => this.#debugRootFile(uri)),
      vscode.commands.registerCommand('greybel.debug.runWithProfiling', (uri?: Uri) => this.#profileFile(uri)),
      vscode.commands.registerCommand('greybel.debug.getProgramName', () => this.#getProgramName()),
      vscode.debug.registerDebugConfigurationProvider('greyscript', new ProjectCheck(projects)),
      vscode.debug.registerDebugAdapterDescriptorFactory(
        'greyscript',
        new InlineDebugAdapterFactory(dispatcher, projects, preview, warning, jobs, windows)
      )
    );
  }

  #runFile(sourceUri: Uri | undefined, isDebug: boolean, profile = false): Thenable<boolean> {
    if (!sourceUri) {
      vscode.window.showErrorMessage('Open a file to run.');

      return Promise.resolve(false);
    }

    return vscode.debug.startDebugging(
      workspace.getWorkspaceFolder(sourceUri),
      {
        type: 'greyscript',
        name: profile ? 'Run File with Profiling' : 'Run File',
        request: 'launch',
        program: sourceUri.scheme === 'file' ? sourceUri.fsPath : sourceUri.toString(),
        noDebug: !isDebug,
        profile
      },
      { noDebug: !isDebug }
    );
  }

  #runFileFromContext(sourceUri: Uri = vscode.window.activeTextEditor.document.uri): Thenable<boolean> {
    return this.#runFile(sourceUri, false);
  }

  #debugFileFromContext(sourceUri: Uri = vscode.window.activeTextEditor.document.uri): Thenable<boolean> {
    return this.#runFile(sourceUri, true);
  }

  #profileFile(sourceUri: Uri | undefined = vscode.window.activeTextEditor?.document.uri): Thenable<boolean> {
    return this.#runFile(sourceUri, false, true);
  }

  async #runRootFile(sourceUri: Uri = vscode.window.activeTextEditor?.document.uri): Promise<boolean> {
    return this.#runEntry(sourceUri, false);
  }

  async #debugRootFile(sourceUri: Uri = vscode.window.activeTextEditor?.document.uri): Promise<boolean> {
    return this.#runEntry(sourceUri, true);
  }

  async #runEntry(sourceUri: Uri | undefined, isDebug: boolean): Promise<boolean> {
    if (!sourceUri) return this.#runFile(undefined, isDebug);

    let entry: Uri;

    try {
      entry = await this.#projects.getEntry(sourceUri);
    } catch (error) {
      ProjectFailureReporter.show(ProjectCheck.getFailurePrefix(isDebug), error);

      return false;
    }

    return this.#runFile(entry, isDebug);
  }

  async #getProgramName(): Promise<string | undefined> {
    const target = vscode.window.activeTextEditor?.document.uri.toString();

    if (target) return target;

    const rootPath = vscode.workspace.rootPath;

    if (!rootPath) {
      const value = await vscode.window.showInputBox({
        placeHolder: 'Enter the full file path',
        value: 'test.src'
      });

      if (!value) return;

      return value;
    }

    const value = await vscode.window.showInputBox({
      placeHolder: 'Enter the name of a .src, .gs, or .ms file in the workspace folder',
      value: 'test.src'
    });

    if (!value) return;

    return Uri.joinPath(Uri.file(rootPath), value).toString();
  }
}

class ProjectCheck implements vscode.DebugConfigurationProvider {
  readonly #projects: ProjectReader;

  constructor(projects: ProjectReader) {
    this.#projects = projects;
  }

  static getFailurePrefix(isDebug: boolean): string {
    return isDebug ? "Couldn't debug" : "Couldn't run";
  }

  /** `undefined` cancels the launch without the dialog VS Code shows for a failing debug adapter. */
  async resolveDebugConfigurationWithSubstitutedVariables(
    _folder: vscode.WorkspaceFolder | undefined,
    configuration: vscode.DebugConfiguration
  ): Promise<vscode.DebugConfiguration | undefined> {
    const program: unknown = configuration.program;

    if (typeof program !== 'string') return configuration;

    try {
      await this.#projects.read(parseUri(program), readManifestProfile(configuration.manifestProfile));
    } catch (error) {
      ProjectFailureReporter.show(ProjectCheck.getFailurePrefix(configuration.noDebug !== true), error);

      return undefined;
    }

    return configuration;
  }
}

class InlineDebugAdapterFactory implements vscode.DebugAdapterDescriptorFactory {
  readonly #dispatcher: ProgramDispatcher;
  readonly #projects: ProjectReader;
  readonly #preview: Preview;
  readonly #warning: HookVersionWarning;
  readonly #jobs: JobList;
  readonly #windows: RunWindowFactory;

  constructor(
    dispatcher: ProgramDispatcher,
    projects: ProjectReader,
    preview: Preview,
    warning: HookVersionWarning,
    jobs: JobList,
    windows: RunWindowFactory
  ) {
    this.#dispatcher = dispatcher;
    this.#projects = projects;
    this.#preview = preview;
    this.#warning = warning;
    this.#jobs = jobs;
    this.#windows = windows;
  }

  async createDebugAdapterDescriptor(session: vscode.DebugSession): Promise<vscode.DebugAdapterDescriptor> {
    const program: string | undefined = session.configuration.program;
    const document = program === undefined ? session.workspaceFolder?.uri : parseUri(program);
    let seed: string | undefined;

    if (new Configuration().getSettings().interpreter.environmentType === Environment.Mock && document !== undefined) {
      const manifestProfile = readManifestProfile(session.configuration.manifestProfile);

      seed = (await this.#projects.read(document, manifestProfile)).manifest.run.seed;
    }

    const name = document === undefined ? session.configuration.name : vscode.workspace.asRelativePath(document);
    const title = `${session.configuration.noDebug ? 'Running' : 'Debugging'} ${name}`;

    return new vscode.DebugAdapterInlineImplementation(
      new RuntimeDebugSession(
        await this.#dispatcher.startRuntime(seed, title),
        this.#projects,
        this.#preview,
        this.#warning,
        this.#jobs,
        this.#windows
      )
    );
  }
}
