import { ClientWorkerDriver, type WorkerLike } from '@typeport/duplex-client-driver-worker';
import { ClientChannel, LanguageServerConnection } from 'greybel-lsp-web';
import { Uri } from 'vscode';
import type { BaseLanguageClient, MessageTransports } from 'vscode-languageclient';

import { WorkspaceDocumentProvider } from '../workspace/document-provider';

export class LanguageServerWorker {
  static connect(worker: WorkerLike): MessageTransports {
    const host = ClientWorkerDriver.connect(worker, { server: (transport) => new ClientChannel(transport) });

    void host.channels.server.closeEvent.then(() => host.close());

    const { reader, writer } = new LanguageServerConnection(host.channels.server);

    return { reader, writer };
  }

  static serveFiles(client: BaseLanguageClient): void {
    const documents = new WorkspaceDocumentProvider();

    client.onRequest('custom/read-file', ({ uri }: { uri: string }) => documents.readText(Uri.parse(uri)));
    client.onRequest('custom/find-files', ({ include, exclude }: { include: string; exclude?: string }) =>
      documents.findFiles(include, exclude)
    );
    client.onRequest(
      'custom/find-folder-files',
      ({ uris, include, exclude }: { uris: string[]; include: string; exclude?: string }) =>
        documents.findFolderFiles(uris, include, exclude)
    );
  }
}
