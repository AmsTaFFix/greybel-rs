import { createServer } from 'net';
import vscode from 'vscode';

import { Configuration, SECTION } from '../settings/configuration';
import type { FileTarget, PageRequest, PanelEvent } from './messages';
import { SetupPlan, type SetupForm } from './plan';
import { StatusReportText } from './report-text';
import type { StatusReport } from '../doctor/greyhack-setup.generated';
import type { SetupTool } from './tool';

const FILE_DIALOGS: Record<FileTarget, vscode.OpenDialogOptions> = {
  bepinexZip: { title: 'Choose a BepInEx zip file', filters: { 'Zip files': ['zip'] } },
  hookAssembly: { title: "Choose the message hook's file", filters: { 'Plugin files': ['dll'] } }
};

export class SetupSession {
  readonly #tool: SetupTool;
  readonly #post: (event: PanelEvent) => void;
  #folder: string | undefined;
  #report: StatusReport | null = null;
  #isInProgress = false;

  constructor(tool: SetupTool, post: (event: PanelEvent) => void) {
    this.#tool = tool;
    this.#post = post;
  }

  async receive(request: PageRequest): Promise<void> {
    switch (request.type) {
      case 'ready':
        await this.#publish(true);
        break;
      case 'locate':
        this.#folder = undefined;
        await this.#publish(true);
        break;
      case 'chooseFolder':
        await this.#chooseFolder();
        break;
      case 'chooseFile':
        await this.#chooseFile(request.target);
        break;
      case 'checkPort':
        this.#post({ type: 'portUsage', port: request.port, isInUse: await SetupSession.#isPortInUse(request.port) });
        break;
      case 'copy':
        await vscode.env.clipboard.writeText(request.text);
        break;
      case 'apply':
        await this.#apply(request.form);
        break;
    }
  }

  static #isPortInUse(port: number): Promise<boolean> {
    return new Promise((resolve) => {
      const server = createServer();

      server.once('error', () => resolve(true));
      server.listen(port, '127.0.0.1', () => server.close(() => resolve(false)));
    });
  }

  static #getSettingPort(): number {
    return new Configuration().getSettings().createIngame.port;
  }

  async #publish(hasFormReset: boolean): Promise<void> {
    let locateFailure: string | null = null;

    try {
      this.#report = await this.#tool.readStatus(this.#folder);
    } catch (error) {
      this.#report = null;
      locateFailure = error instanceof Error ? error.message : String(error);
    }

    this.#post({
      type: 'state',
      state: {
        reportText: this.#report === null ? null : StatusReportText.write(this.#report),
        locateFailure,
        settingPort: SetupSession.#getSettingPort(),
        platform: process.platform,
        hasFormReset
      }
    });
  }

  async #chooseFolder(): Promise<void> {
    const folders = await vscode.window.showOpenDialog({
      canSelectFiles: false,
      canSelectFolders: true,
      title: 'Choose the Grey Hack folder'
    });

    if (folders === undefined || folders.length === 0) return;

    this.#folder = folders[0]!.fsPath;
    await this.#publish(true);
  }

  async #chooseFile(target: FileTarget): Promise<void> {
    const files = await vscode.window.showOpenDialog({ ...FILE_DIALOGS[target], canSelectMany: false });

    if (files === undefined || files.length === 0) return;

    this.#post({ type: 'file', target, path: files[0]!.fsPath });
  }

  async #apply(form: SetupForm): Promise<void> {
    if (this.#isInProgress || this.#report === null) return;

    const report = this.#report;
    const result = new SetupPlan(report, SetupSession.#getSettingPort()).createResult(form);

    if (result.kind === 'problem') {
      this.#post({ type: 'failure', message: result.problem });

      return;
    }

    this.#isInProgress = true;

    try {
      let lastReport = report;

      for (const change of result.changes) {
        if (change.kind === 'setPortSetting') {
          await SetupSession.#updatePortSetting(change.port);
          this.#post({ type: 'progress', message: `Set greybel.createIngame.port to ${change.port}.` });
          continue;
        }

        lastReport = await this.#tool.change(SetupPlan.createMessage(change), report.status.folder, (message) =>
          this.#post({ type: 'progress', message })
        );
      }

      this.#post({ type: 'completion', message: lastReport.readinessText });
      await this.#publish(true);
    } catch (error) {
      this.#post({ type: 'failure', message: error instanceof Error ? error.message : String(error) });
      await this.#publish(false);
    } finally {
      this.#isInProgress = false;
    }
  }

  static async #updatePortSetting(port: number): Promise<void> {
    const configuration = vscode.workspace.getConfiguration(SECTION);
    const target =
      configuration.inspect('createIngame.port')?.workspaceValue === undefined
        ? vscode.ConfigurationTarget.Global
        : vscode.ConfigurationTarget.Workspace;

    await configuration.update('createIngame.port', port, target);
  }
}
