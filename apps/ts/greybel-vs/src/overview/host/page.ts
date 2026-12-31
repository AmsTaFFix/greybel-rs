import type { Uri, Webview } from 'vscode';

import { createPreactPage } from '../../webview/preact-page';

export function createOverviewPage(webview: Webview, extensionUri: Uri): string {
  return createPreactPage(webview, extensionUri, { name: 'overview', title: 'Greybel', subject: 'the Overview' });
}
