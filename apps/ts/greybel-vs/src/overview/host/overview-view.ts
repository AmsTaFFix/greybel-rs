import vscode, { type Extension, type Uri } from 'vscode';

import type { BuilderTaskRunner } from '../../builder/task-runner';
import { Feature } from '../../feature';
import { LaunchConfigurationCommand } from '../../debug/launch-configuration-command';
import type { JobList } from '../../jobs/job-list';
import type { DaemonLink } from '../../daemon/link';
import type { WorldService, WorldStorage } from '../../daemon/world';
import { SECTION } from '../../settings/configuration';
import { SetupPanel } from '../../setup/panel';
import { GameSetupPrompt } from '../../setup/prompt';
import { ToolchainPrompt } from '../../daemon/toolchain/prompt';
import { DoctorMonitor } from './monitors/doctor-monitor';
import { GameMonitor } from './monitors/game-monitor';
import { WorldMonitor } from './monitors/world-monitor';
import type { ActionCommand, OverviewEvent, OverviewRequest, OverviewState } from '../messages';
import { ACTIONS, createOverviewState, createWorldEntries, type NativeAccess } from './overview-state';
import { createOverviewPage } from './page';
import { LibraryUri } from '../../language-server/library-uri';
import type { ProjectReader } from '../../project/reader';
import { ProjectMonitor } from './monitors/project-monitor';

const SOURCE_ACTIONS: readonly ActionCommand[] = [
  'greybel.buildRootFile',
  'greybel.debug.runRootFile',
  'greybel.debug.debugRootFile'
];

const ENTRY_ACTIONS: readonly ActionCommand[] = ['greybel.debug.runWithProfiling', 'greybel.import'];

export class Overview extends Feature implements vscode.WebviewViewProvider {
  static readonly VIEW = 'greybel.overview';
  static readonly SETTINGS_COMMAND = 'workbench.action.openSettings';

  readonly #extensionUri: Uri;
  readonly #extensionId: string;
  readonly #jobs: JobList;
  readonly #world: WorldService;
  readonly #worlds: WorldMonitor | undefined;
  readonly #access: NativeAccess;
  readonly #link: DaemonLink | undefined;
  readonly #monitor: GameMonitor | undefined;
  readonly #doctor: DoctorMonitor | undefined;
  readonly #projects: ProjectReader;
  readonly #project: ProjectMonitor;
  #view: vscode.WebviewView | undefined;
  #setupPanel: SetupPanel | undefined;
  #activeCount = 0;

  constructor(
    extension: Extension<unknown>,
    jobs: JobList,
    world: WorldService,
    worldStorage: WorldStorage | undefined,
    tasks: BuilderTaskRunner,
    projects: ProjectReader,
    access: NativeAccess
  ) {
    super();
    this.#extensionUri = extension.extensionUri;
    this.#extensionId = extension.id;
    this.#jobs = jobs;
    this.#world = world;
    this.#worlds = worldStorage === undefined ? undefined : new WorldMonitor(worldStorage);
    this.#access = access;
    this.#link = 'daemonLink' in access ? access.daemonLink : undefined;
    this.#monitor = 'setupTool' in access ? new GameMonitor(access.setupTool, access.gameWatch) : undefined;
    this.#doctor = 'doctorTool' in access ? new DoctorMonitor(access.doctorTool) : undefined;
    this.#projects = projects;
    this.#project = new ProjectMonitor(projects);

    this.register(
      vscode.window.registerWebviewViewProvider(Overview.VIEW, this, {
        webviewOptions: { retainContextWhenHidden: true }
      }),
      this.#project,
      this.#project.onDidChange(() => this.#publish()),
      jobs.onDidChange(() => this.#onJobChange()),
      vscode.commands.registerCommand('greybel.rerunJob', (id: number) => this.rerun(id)),
      vscode.commands.registerCommand('greybel.profiler.showProfile', (id: number) => this.showProfile(id)),
      vscode.window.onDidChangeWindowState((state) => {
        if (!state.focused || !this.#view?.visible || !this.#isDaemonRunning()) return;

        void this.#monitor?.refresh();
      }),
      vscode.workspace.onDidChangeConfiguration((event) => {
        if (!event.affectsConfiguration(`${SECTION}.createIngame.port`) || !this.#isDaemonRunning()) return;

        void this.#monitor?.refresh();
      })
    );

    if (this.#link !== undefined)
      this.register(
        this.#link.subscribeState((state) => {
          this.#publish();
          if (state.kind !== 'running' || this.#view?.visible !== true) return;

          this.#refreshDaemonPanes();
        })
      );

    if (this.#worlds !== undefined)
      this.register(
        this.#worlds,
        this.#worlds.onDidChange(() => this.#publish())
      );

    if (this.#doctor !== undefined)
      this.register(
        this.#doctor,
        this.#doctor.onDidChange(() => this.#publish())
      );

    if (this.#monitor === undefined) return;

    this.register(
      this.#monitor,
      { dispose: () => this.#monitor?.stopSessionWatch() },
      this.#monitor.onDidChange(() => this.#publish()),
      this.#monitor.onDidChangeReachability(() => void this.#doctor?.refresh())
    );

    if (!('createSetup' in access)) return;

    this.#setupPanel = new SetupPanel(this.#extensionUri, access.createSetup, () => {
      if (!this.#isDaemonRunning()) return;

      void this.#monitor?.refresh();
      void this.#doctor?.refresh();
    });
    this.register(
      this.#setupPanel,
      vscode.commands.registerCommand(GameSetupPrompt.COMMAND, () => this.openSetup())
    );
  }

  resolveWebviewView(view: vscode.WebviewView): void {
    this.#view = view;
    view.webview.options = {
      enableScripts: true,
      localResourceRoots: [vscode.Uri.joinPath(this.#extensionUri, 'dist')]
    };
    view.webview.html = createOverviewPage(view.webview, this.#extensionUri);
    view.webview.onDidReceiveMessage((request: OverviewRequest) => this.receive(request));
    view.onDidChangeVisibility(() => {
      this.#updateSessionWatch();
      this.#worlds?.setWatched(view.visible);
      if (!view.visible || !this.#isDaemonRunning()) return;

      this.#refreshDaemonPanes();
    });
    view.onDidDispose(() => {
      if (this.#view !== view) return;

      this.#view = undefined;
      this.#updateSessionWatch();
      this.#worlds?.setWatched(false);
    });
    this.#updateSessionWatch();
    this.#worlds?.setWatched(view.visible);
  }

  #updateSessionWatch(): void {
    if (this.#view?.visible !== true) {
      this.#monitor?.stopSessionWatch();

      return;
    }

    this.#monitor?.startSessionWatch();
    if (!this.#isDaemonRunning()) return;

    void this.#monitor?.refreshSession();
  }

  refreshWorlds(): Promise<void> {
    return this.#worlds?.refresh() ?? Promise.resolve();
  }

  #isDaemonRunning(): boolean {
    return this.#link?.state.kind === 'running';
  }

  #refreshDaemonPanes(): void {
    void this.#monitor?.refresh();
    void this.#doctor?.refresh();
    void this.refreshWorlds();
  }

  openSetup(): void {
    this.#setupPanel?.show();
  }

  async rerun(id: number): Promise<void> {
    const rerun = this.#jobs.records.find((record) => record.id === id)?.rerun;

    if (rerun === undefined) return;

    if (rerun.kind === 'build') {
      await vscode.commands.executeCommand('greybel.buildAgain', rerun);

      return;
    }

    const folder = vscode.workspace.workspaceFolders?.find((item) => item.uri.toString() === rerun.folder);

    if (rerun.folder !== undefined && folder === undefined) {
      void vscode.window.showErrorMessage('The workspace folder of this run is no longer open.');

      return;
    }

    await vscode.debug.startDebugging(folder, rerun.configuration, {
      noDebug: rerun.configuration.noDebug ?? false
    });
  }

  async showProfile(id: number): Promise<void> {
    await vscode.commands.executeCommand(`${Overview.VIEW}.focus`);
    this.#post({ type: 'showProfile', id });
  }

  async #openSource(location: { uri: string; line: number; character: number }): Promise<void> {
    const document = await vscode.workspace.openTextDocument(LibraryUri.parseProtocol(location.uri));
    const position = new vscode.Position(Math.max(0, location.line - 1), Math.max(0, location.character - 1));

    await vscode.window.showTextDocument(document, { selection: new vscode.Range(position, position) });
  }

  async receive(request: OverviewRequest): Promise<void> {
    switch (request.type) {
      case 'ready':
        this.#publish();
        void this.#project.refresh();
        if (this.#isDaemonRunning()) this.#refreshDaemonPanes();
        break;
      case 'refresh':
        await this.#monitor?.refresh();
        break;
      case 'retryDaemon':
        await this.#link?.open().catch(() => {});
        break;
      case 'cancelJob':
        this.#jobs.cancel(request.id);
        break;
      case 'clearHistory':
        this.#jobs.clearHistory();
        break;
      case 'rerunJob':
        await this.rerun(request.id);
        break;
      case 'openSource':
        await this.#openSource(request.location);
        break;
      case 'openOutput':
        await vscode.commands.executeCommand('greybel.preview', request.sourceId);
        break;
      case 'openFile':
        await vscode.window.showTextDocument(vscode.Uri.parse(request.uri));
        break;
      case 'deleteWorld':
        await this.#deleteWorld(request.seed, request.isRunning);
        break;
      case 'run':
        await this.#run(request.command);
        break;
      case 'selectEntry':
        await this.#selectEntry(vscode.Uri.parse(request.uri));
        break;
      case 'selectBuildEntries':
        await this.#selectBuildEntries(request.uris.map((uri) => vscode.Uri.parse(uri)));
        break;
      case 'selectProfile':
        await this.#selectProfile(request.profile ?? undefined);
        break;
      case 'openSetup':
        this.openSetup();
        break;
      case 'openSettings':
        await vscode.commands.executeCommand(Overview.SETTINGS_COMMAND, `@ext:${this.#extensionId}`);
        break;
      case 'createLaunchConfigurations':
        await vscode.commands.executeCommand(LaunchConfigurationCommand.COMMAND, this.#project.source);
        break;
      case 'checkHealth':
        await this.#doctor?.refresh();
        break;
      case 'applyFix':
        await this.applyFix(request.fix);
        break;
      case 'installNativePrograms':
        if ('canInstall' in this.#access && this.#access.canInstall) {
          await vscode.commands.executeCommand(ToolchainPrompt.COMMAND);
        }

        break;
    }
  }

  async #run(command: ActionCommand): Promise<void> {
    if (!ACTIONS.includes(command)) return;

    const file = await this.#getFile(command);

    await vscode.commands.executeCommand(command, ...(file === undefined ? [] : [file]));
  }

  async #getFile(command: ActionCommand): Promise<vscode.Uri | undefined> {
    const source = this.#project.source;

    if (source === undefined) return undefined;
    if (SOURCE_ACTIONS.includes(command)) return source;
    if (ENTRY_ACTIONS.includes(command)) return this.#projects.getEntry(source).catch(() => source);

    return undefined;
  }

  async #selectEntry(entry: vscode.Uri): Promise<void> {
    const source = this.#project.source;

    if (source === undefined) return;

    await this.#projects.writeEntry(source, entry);
  }

  async #selectBuildEntries(entries: readonly vscode.Uri[]): Promise<void> {
    const source = this.#project.source;

    if (source === undefined) return;

    await this.#projects.writeBuildEntries(source, entries);
  }

  async #selectProfile(profile: string | undefined): Promise<void> {
    const source = this.#project.source;

    if (source === undefined) return;

    await this.#projects.writeProfile(source, profile);
  }

  refreshHealth(): Promise<void> {
    return this.#doctor?.refresh() ?? Promise.resolve();
  }

  async applyFix(id: string): Promise<boolean> {
    const isFixSuccessful = (await this.#doctor?.applyFix(id)) ?? false;

    if (isFixSuccessful) void this.#monitor?.refresh();

    return isFixSuccessful;
  }

  deleteWorld(seed: string, stop: boolean): Promise<void> {
    return this.#worlds?.delete(seed, stop) ?? Promise.resolve();
  }

  async #deleteWorld(seed: string, isRunning: boolean): Promise<void> {
    const interruptionText = isRunning ? ' Programs running in it will stop.' : '';
    const choice = await vscode.window.showWarningMessage(
      `Delete the saved world of seed "${seed}"?${interruptionText}`,
      { modal: true },
      'Delete'
    );

    if (choice !== 'Delete') return;

    try {
      await this.deleteWorld(seed, isRunning);
    } catch (error) {
      void vscode.window.showErrorMessage(
        `The saved world wasn't deleted: ${error instanceof Error ? error.message : String(error)}`
      );
    }
  }

  #onJobChange(): void {
    const activeCount = this.#jobs.records.filter((record) => record.outcome === undefined).length;

    if (activeCount < this.#activeCount && this.#isDaemonRunning()) void this.#monitor?.refresh();
    this.#activeCount = activeCount;
    this.#publish();
  }

  get state(): OverviewState {
    const worlds = this.#worlds?.worlds ?? null;

    return createOverviewState({
      project: this.#project,
      jobs: this.#jobs,
      game: this.#monitor,
      doctor: this.#doctor,
      world: this.#world,
      worldEntries: worlds === null ? null : createWorldEntries(worlds),
      access: this.#access
    });
  }

  #publish(): void {
    this.#post({ type: 'state', state: this.state });
  }

  #post(event: OverviewEvent): void {
    void this.#view?.webview.postMessage(event);
  }
}
