import vscode from 'vscode';

import { Configuration } from '../settings/configuration';

const BUILD_TIMEOUT = 5 * 60 * 1000;

class BuildDispatcher {
  readonly #startEvent = new vscode.EventEmitter<void>();
  readonly #failureEvent = new vscode.EventEmitter<Error>();
  readonly #completionEvent = new vscode.EventEmitter<boolean>();
  readonly onStart = this.#startEvent.event;
  readonly onFailure = this.#failureEvent.event;
  readonly onCompletion = this.#completionEvent.event;

  #buildCommand: (() => Promise<void>) | null;
  readonly #delay: number;
  #timer: NodeJS.Timeout | null;
  #active: boolean;
  #runCount: number;

  constructor(buildCommand: () => Promise<void>, delay: number = 1000) {
    this.#buildCommand = buildCommand;
    this.#delay = delay;
    this.#active = false;
    this.#timer = null;
    this.#runCount = 0;
  }

  run(): void {
    if (this.#active) return;
    if (this.#runCount > 0) return;

    clearTimeout(this.#timer);

    this.#timer = setTimeout(async () => {
      let success = false;

      try {
        this.#active = true;
        this.#startEvent.fire();
        await this.#runWithTimeout(this.#buildCommand!());
        success = true;
      } catch (error) {
        this.#failureEvent.fire(error);
      } finally {
        this.#active = false;
        this.#runCount++;
        this.#completionEvent.fire(success);
      }
    }, this.#delay);
  }

  hasCompletedBuild(): boolean {
    return this.#runCount > 0;
  }

  dispose(): void {
    this.#startEvent.dispose();
    this.#failureEvent.dispose();
    this.#completionEvent.dispose();
    this.#buildCommand = null;

    if (!this.#timer) return;
    clearTimeout(this.#timer);
    this.#timer = null;
  }

  static #wait(milliseconds: number): Promise<void> {
    return new Promise((resolve) => setTimeout(resolve, milliseconds));
  }

  #runWithTimeout<T>(promise: Promise<T>): Promise<T> {
    return Promise.race([
      BuildDispatcher.#wait(BUILD_TIMEOUT).then(() =>
        Promise.reject(new Error(`the build timed out after ${BUILD_TIMEOUT} ms`))
      ),
      promise
    ]);
  }
}

export class Watcher implements vscode.Disposable {
  readonly #buildCommand: () => Promise<void>;
  readonly #isSource: (uri: vscode.Uri) => Promise<boolean>;
  readonly #settingListener: vscode.Disposable;
  #fileWatcher: vscode.FileSystemWatcher | undefined;
  #dispatcher: BuildDispatcher | undefined;
  #changeCount = 0;

  constructor(buildCommand: () => Promise<void>, isSource: (uri: vscode.Uri) => Promise<boolean>) {
    this.#buildCommand = buildCommand;
    this.#isSource = isSource;
    this.#settingListener = vscode.workspace.onDidChangeConfiguration((event) => {
      if (!event.affectsConfiguration('greybel.transpiler.watch')) return;
      this.#applySetting();
    });
    this.#applySetting();
  }

  dispose(): void {
    this.#settingListener.dispose();
    this.#stop();
  }

  #applySetting(): void {
    if (!new Configuration().getSettings().transpiler.watch) {
      this.#stop();

      return;
    }

    this.#start();
  }

  #start(): void {
    if (this.#fileWatcher !== undefined) return;

    this.#fileWatcher = vscode.workspace.createFileSystemWatcher('**/*');
    this.#fileWatcher.onDidChange((uri) => this.#onDidChange(uri));
    this.#fileWatcher.onDidCreate((uri) => this.#onDidChange(uri));
    this.#fileWatcher.onDidDelete((uri) => this.#onDidChange(uri));
  }

  #stop(): void {
    this.#fileWatcher?.dispose();
    this.#fileWatcher = undefined;
    this.#dispatcher?.dispose();
    this.#dispatcher = undefined;
    this.#changeCount = 0;
  }

  async #onDidChange(uri: vscode.Uri): Promise<void> {
    if (!(await this.#isSource(uri))) return;

    this.#changeCount++;
    this.#scheduleBuild();
  }

  #scheduleBuild(): void {
    if (this.#dispatcher) {
      this.#dispatcher.run();
    } else if (this.#changeCount > 0) {
      const dispatcher = new BuildDispatcher(this.#buildCommand);

      this.#dispatcher = dispatcher;
      dispatcher.onStart(() => {
        this.#changeCount = 0;
      });
      dispatcher.onFailure((error) => {
        console.error(`The build failed: ${error.message}`);
      });
      dispatcher.onCompletion(() => {
        dispatcher.dispose();
        if (this.#dispatcher !== dispatcher) return;
        this.#dispatcher = undefined;
        this.#scheduleBuild();
      });
      dispatcher.run();
    }
  }
}
