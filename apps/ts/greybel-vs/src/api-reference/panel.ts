import { EditorChannel, EditorRouter, type OpenDocument } from 'greybel-api-reference-web/editor';
import vscode, { Uri } from 'vscode';

import { Feature } from '../feature';
import { PageConnection } from '../webview/page-connection';
import { createApiReferencePage } from './page';

export class ApiReference extends Feature {
  readonly #extensionUri: Uri;
  #panel: vscode.WebviewPanel | undefined;

  constructor(extensionUri: Uri) {
    super();
    this.#extensionUri = extensionUri;
    this.register(
      vscode.commands.registerCommand('greybel.api', () => this.open()),
      { dispose: () => this.#panel?.dispose() }
    );
  }

  open(): void {
    if (this.#panel !== undefined) {
      this.#panel.reveal();

      return;
    }

    const panel = vscode.window.createWebviewPanel('greyScriptAPI', 'GreyScript API', vscode.ViewColumn.Beside, {
      enableScripts: true,
      localResourceRoots: [this.#extensionUri]
    });

    new PageConnection(panel, (transport) => new EditorChannel(transport, { routers: [new WorkbenchEditor()] }));
    panel.webview.html = createApiReferencePage(panel.webview, this.#extensionUri);
    panel.onDidDispose(() => {
      this.#panel = undefined;
    });
    this.#panel = panel;
  }
}

export class WorkbenchEditor extends EditorRouter {
  override async handleOpenDocument(message: OpenDocument): Promise<void> {
    const document = await vscode.workspace.openTextDocument({ content: message.content, language: 'greyscript' });

    await vscode.window.showTextDocument(document, { viewColumn: vscode.ViewColumn.Beside, preview: false });
  }
}
