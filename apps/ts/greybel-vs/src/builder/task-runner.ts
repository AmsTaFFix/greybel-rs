import { EditorChannel as DocumentsChannel } from 'greybel-documents-host-provider';
import {
  type Build,
  type BuildResult,
  type DeployProgress,
  EditorChannel,
  EditorRouter,
  type HookVersionNotice,
  type Import,
  type Transform
} from 'greybel-builder';

import { CancellationError } from 'vscode';

import { type JobControl, JobProgress } from '../jobs/job';
import type { ProgramDispatcher } from '../daemon/dispatcher';
import type { HookVersionWarning } from '../setup/hook-version-warning';
import { WorkspaceDocumentProvider } from '../workspace/document-provider';

class BuilderEditor extends EditorRouter {
  readonly #warning: HookVersionWarning;
  readonly #control: JobControl | undefined;

  constructor(warning: HookVersionWarning, control: JobControl | undefined) {
    super();
    this.#warning = warning;
    this.#control = control;
  }

  override handleHookVersionNotice(notice: HookVersionNotice): void {
    this.#warning.show(notice);
  }

  override handleDeployProgress(progress: DeployProgress): void {
    this.#control?.report(JobProgress.createFromDeploy(progress));
  }
}

export class BuilderTaskRunner {
  readonly #dispatcher: ProgramDispatcher;
  readonly #warning: HookVersionWarning;

  constructor(dispatcher: ProgramDispatcher, warning: HookVersionWarning) {
    this.#dispatcher = dispatcher;
    this.#warning = warning;
  }

  /** Cancelling stops the builder, which makes the message hook dispose its build. */
  build(message: Build, control?: JobControl): Promise<BuildResult> {
    return this.#run((builder) => builder.send(message), control);
  }

  /** Cancelling stops the builder, which makes the message hook dispose its build. */
  import(message: Import, control?: JobControl): Promise<number> {
    return this.#run((builder) => builder.send(message), control);
  }

  transform(message: Transform): Promise<string> {
    return this.#run((builder) => builder.send(message));
  }

  async #run<T>(runTask: (builder: EditorChannel) => Promise<T>, control?: JobControl): Promise<T> {
    const task = await this.#dispatcher.startBuilder();
    const { session } = task;
    const builder = new EditorChannel(session.transport).use(new BuilderEditor(this.#warning, control));
    const cancellation = control?.cancellation;
    const stopListener = cancellation?.onCancellationRequested(() => session.close());

    new DocumentsChannel(session.transport).use(new WorkspaceDocumentProvider());
    try {
      return await task.awaitStartup(builder, runTask(builder));
    } catch (error) {
      if (cancellation?.isCancellationRequested) throw new CancellationError();

      throw error;
    } finally {
      stopListener?.dispose();
      builder.close();
      session.close();
    }
  }
}
