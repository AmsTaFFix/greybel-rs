import * as vscode from 'vscode';
import { ClientToolchain, ToolchainStore } from 'greybel-daemon-client';
import type { ControlledTask } from 'greybel-daemon-client/web';
import { ManifestText, Project } from 'greybel-project';
import { EditorRouter, type Exit } from 'greybel-runtime';
import { URI } from 'vscode-uri';

import { NativeDaemon } from '../../../src/daemon/native';
import { NativeToolchain } from '../../../src/daemon/native-toolchain';
import { ToolchainVersion } from '../../../src/daemon/toolchain/version';
import { WebAssemblyDaemon } from '../../../src/daemon/web-assembly/host';
import { NodeWorkerFactory } from '../../../src/daemon/web-assembly/node-worker';
import { BrowserWorkerFactory } from '../../../src/daemon/web-assembly/worker';
import type { FeatureContainer } from '../../../src/feature-container';
import { RuntimeConnection } from '../../../src/runtime/connection';
import type { RunWindowFactory } from '../../../src/script-window/run-window-manager';
import type { TerminalPage } from '../../../src/runtime/terminal-page';
import { RUNS_WEB_ASSEMBLY } from './programs';
import { extensionUnderTest } from './webview';

const SEED = 'terminal-test';
const REPEAT_DELAY_MS = 400;
const REPEAT_INTERVAL_MS = 40;

function sleep(milliseconds: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, milliseconds));
}

export class TerminalRecorder {
  readonly page: TerminalPage;
  readonly output: string[] = [];
  readonly #connection: RuntimeConnection;
  readonly #daemon: WebAssemblyDaemon | undefined;

  private constructor(task: ControlledTask, daemon: WebAssemblyDaemon | undefined, windows: RunWindowFactory) {
    this.#daemon = daemon;
    this.#connection = new RuntimeConnection(
      task,
      new (class extends EditorRouter {})(),
      { show: () => undefined },
      windows
    );
    this.page = this.#connection.page;
    this.page.terminal.outputEmitter.event((data) => this.output.push(data));
  }

  static async start(): Promise<TerminalRecorder> {
    const extension = extensionUnderTest();
    const { extensionUri } = extension;
    const { scriptWindows } = (await extension.activate()) as FeatureContainer;

    if (vscode.env.uiKind === vscode.UIKind.Web) {
      return TerminalRecorder.#startInWorkers(
        new WebAssemblyDaemon(extensionUri, new BrowserWorkerFactory()),
        scriptWindows
      );
    }

    if (RUNS_WEB_ASSEMBLY) {
      const scope = vscode.Uri.joinPath(extensionUri, 'dist', 'node-worker-scope.js');

      return TerminalRecorder.#startInWorkers(
        new WebAssemblyDaemon(extensionUri, new NodeWorkerFactory(scope)),
        scriptWindows
      );
    }

    // ExtensionToolchain cannot bundle for the web.
    const { dispatcher } = new NativeDaemon(
      new NativeToolchain(new ClientToolchain(ToolchainStore.createForCurrentUser(), ToolchainVersion.VERSION))
    );

    return new TerminalRecorder(await dispatcher.startRuntime(SEED, 'Terminal test'), undefined, scriptWindows);
  }

  static async #startInWorkers(daemon: WebAssemblyDaemon, windows: RunWindowFactory): Promise<TerminalRecorder> {
    return new TerminalRecorder(await daemon.dispatcher.startRuntime(SEED, 'Terminal test'), daemon, windows);
  }

  async awaitOutput(data: string): Promise<void> {
    while (!this.output.join('').includes(data)) await new Promise((resolve) => setTimeout(resolve, 50));
  }

  /** `manifest` is the text of the greybel.json the program runs with. */
  async run(program: vscode.Uri, manifest = '{}'): Promise<Exit> {
    const folder = vscode.workspace.getWorkspaceFolder(program)!.uri;
    const project = await Project.open(URI.from(program), {
      folder: URI.from(folder),
      fallback: new ManifestText(manifest).read(),
      read: async () => undefined
    });

    return this.#connection.runtime.send(project.createLaunch(URI.from(program), project.createEnvironment()));
  }

  type(text: string): Promise<void> {
    return new Promise((resolve) => {
      let input = '';
      const listener = this.page.terminal.onInput((chunk) => {
        input += chunk;
        if (input.length < text.length) return;
        listener.dispose();
        resolve();
      });

      this.page.terminal.terminal.sendText(text, false);
    });
  }

  async sendRepeats(text: string, durationMilliseconds: number): Promise<void> {
    const start = Date.now();

    this.page.terminal.terminal.sendText(text, false);
    await sleep(REPEAT_DELAY_MS);
    while (Date.now() - start < durationMilliseconds) {
      this.page.terminal.terminal.sendText(text, false);
      await sleep(REPEAT_INTERVAL_MS);
    }
  }

  dispose(): void {
    this.page.terminal.dispose();
    this.#connection.close();
    this.#daemon?.dispose();
  }
}
