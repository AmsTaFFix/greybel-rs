import * as vscode from 'vscode';
import { ClientWorkerDriver } from '@typeport/duplex-client-driver-worker';
import { ProgramChannel } from 'greybel-io-web/program';

import { createPreviewPage } from '../../../src/preview/page';
import { WebviewTarget } from '../../../src/webview/target';
import { extensionUnderTest } from './webview';

export interface PreviewPage {
  readonly panel: vscode.WebviewPanel;
  readonly channel: ProgramChannel;
}

export function openPreviewPage(): PreviewPage {
  const extension = extensionUnderTest();
  const panel = vscode.window.createWebviewPanel('greyHackOutputPreviewTest', 'Preview test', vscode.ViewColumn.One, {
    enableScripts: true,
    localResourceRoots: [extension.extensionUri]
  });

  panel.webview.html = createPreviewPage(panel.webview, extension.extensionUri);

  const page = ClientWorkerDriver.adopt(new WebviewTarget(panel.webview));
  const channel = new ProgramChannel(page.transport);

  page.start();
  panel.onDidDispose(() => {
    channel.close();
    page.dispose();
  });

  return { panel, channel };
}
