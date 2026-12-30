import { EditorChannel as DocumentsChannel } from 'greybel-documents-host-provider';
import { PageChannel } from 'greybel-io-web';
import { EditorChannel, type EditorRouter } from 'greybel-runtime';
import { TerminalChannel } from 'greyhack-terminal-text';
import type { ControlledTask } from 'greybel-daemon-client/web';

import type { PreviewOutput } from '../preview/source-list';
import type { RunWindowFactory } from '../script-window/run-window-manager';
import { WorkspaceDocumentProvider } from '../workspace/document-provider';
import { TerminalPage } from './terminal-page';

export class RuntimeConnection {
  readonly runtime: EditorChannel;
  readonly page: TerminalPage;
  readonly #task: ControlledTask;

  constructor(task: ControlledTask, editor: EditorRouter, preview: PreviewOutput, windows: RunWindowFactory) {
    const { transport } = task.session;

    this.#task = task;
    this.page = new TerminalPage(new TerminalChannel(transport), new PageChannel(transport), preview, windows);
    this.runtime = new EditorChannel(transport, { routers: [editor] });
    new DocumentsChannel(transport, { routers: [new WorkspaceDocumentProvider()] });
  }

  awaitStartup<T>(request: Promise<T>): Promise<T> {
    return this.#task.awaitStartup(this.runtime, request);
  }

  close(): void {
    this.page.end();
    this.runtime.close();
    this.#task.session.close();
  }
}
