import type { Extension, Memento } from 'vscode';

import { ApiReference } from './api-reference/panel';
import { BuildCommand } from './commands/build';
import { BuilderTaskRunner } from './builder/task-runner';
import { Overview } from './overview/host/overview-view';
import type { NativeAccess } from './overview/host/overview-state';
import { CreateManifestCommand } from './commands/create-manifest';
import { DebugController } from './debug/controller';
import { LaunchConfigurationCommand } from './debug/launch-configuration-command';
import { Feature } from './feature';
import { JobList } from './jobs/job-list';
import { LibraryDocumentProvider } from './language-server/library-document-provider';
import type { ProgramDispatcher } from './daemon/dispatcher';
import type { WorldStorage } from './daemon/world';
import type { LanguageServerHost } from './language-server/host';
import { NextErrorCommand } from './commands/next-error';
import { ResetWorldCommand } from './commands/reset-world';
import { Preview } from './preview/panel';
import { ProfileLensProvider } from './profiler/code-lens';
import { ScriptWindowManager } from './script-window/manager';
import { EntryPicker } from './project/entry-picker';
import { EntryStore } from './project/entry-store';
import { ProjectReader } from './project/reader';
import { ManifestValidation } from './project/manifest-validation';
import { ProfilePicker } from './project/profile-picker';
import { SettingsSync } from './project/settings';
import { HookVersionWarning } from './setup/hook-version-warning';
import { ShareCommand } from './commands/share';
import { SnippetCommand } from './commands/snippets';
import { TransformCommand } from './commands/transform';

export class FeatureContainer extends Feature {
  readonly projects: ProjectReader;
  readonly builderTasks: BuilderTaskRunner;
  readonly jobs: JobList;
  readonly overview: Overview;
  readonly preview: Preview;
  readonly scriptWindows: ScriptWindowManager;

  private constructor(
    extension: Extension<unknown>,
    dispatcher: ProgramDispatcher,
    languageServer: LanguageServerHost,
    worldStorage: WorldStorage | undefined,
    settings: SettingsSync,
    state: Memento,
    native: NativeAccess
  ) {
    super();

    const { extensionUri } = extension;

    this.jobs = new JobList(state);

    const server = languageServer.start();

    const entries = new EntryStore(state);

    this.projects = new ProjectReader(server, settings, entries);

    const hookVersionWarning = new HookVersionWarning();

    this.builderTasks = new BuilderTaskRunner(dispatcher, hookVersionWarning);
    this.overview = new Overview(
      extension,
      this.jobs,
      dispatcher.world,
      worldStorage,
      this.builderTasks,
      this.projects,
      native
    );
    settings.watch();

    this.preview = new Preview(extensionUri, this.jobs);
    this.scriptWindows = new ScriptWindowManager(extensionUri, state, this.preview);

    this.register(
      this.jobs,
      this.overview,
      new ProfileLensProvider(this.jobs),
      settings,
      new ManifestValidation(),
      entries,
      new ProfilePicker(this.projects),
      new EntryPicker(this.projects),
      this.preview,
      this.scriptWindows,
      new DebugController(dispatcher, this.projects, this.preview, hookVersionWarning, this.jobs, this.scriptWindows),
      new LaunchConfigurationCommand(this.projects),
      new BuildCommand(this.builderTasks, this.projects, this.jobs),
      new TransformCommand(this.builderTasks, this.projects),
      new NextErrorCommand(),
      new ResetWorldCommand(dispatcher.world),
      new ApiReference(extensionUri),
      new SnippetCommand(),
      new ShareCommand(this.projects),
      new CreateManifestCommand(),
      new LibraryDocumentProvider(server)
    );
  }

  static create(
    extension: Extension<unknown>,
    dispatcher: ProgramDispatcher,
    languageServer: LanguageServerHost,
    worldStorage: WorldStorage | undefined,
    state: Memento,
    native: NativeAccess
  ): FeatureContainer {
    return new FeatureContainer(extension, dispatcher, languageServer, worldStorage, new SettingsSync(), state, native);
  }
}
