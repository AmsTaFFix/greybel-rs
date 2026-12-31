import type { Uri, Webview } from 'vscode';

import { createPreactPage } from '../webview/preact-page';

export function createSetupPage(webview: Webview, extensionUri: Uri): string {
  return createPreactPage(webview, extensionUri, {
    name: 'setup',
    title: 'Grey Hack Setup',
    subject: 'the setup page'
  });
}
