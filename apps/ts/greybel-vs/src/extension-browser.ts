import { ExtensionContext } from 'vscode';

import { FeatureContainer } from './feature-container';
import { LanguageServer } from './language-server/web-client';
import { WebAssemblyDaemon } from './daemon/web-assembly/host';
import { BrowserWorkerFactory } from './daemon/web-assembly/worker';

export async function activate(context: ExtensionContext) {
  const { extensionUri } = context;
  const daemon = new WebAssemblyDaemon(extensionUri, new BrowserWorkerFactory());
  const languageServer = new LanguageServer(extensionUri);
  const features = FeatureContainer.create(
    context.extension,
    daemon.dispatcher,
    languageServer,
    undefined,
    context.workspaceState,
    {
      unavailability:
        'VS Code for the Web has no connection to Grey Hack. Use VS Code on the desktop to import into the game.',
      doctorUnavailability:
        "VS Code for the Web runs Greybel's programs in workers of the extension, which updates with the extension.",
      canInstall: false
    }
  );

  context.subscriptions.push(daemon, languageServer, features);

  return features;
}

export function deactivate() {}
