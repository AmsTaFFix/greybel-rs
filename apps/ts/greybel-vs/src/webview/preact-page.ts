import { NPM_CDN } from 'greybel-endpoints';
import { Uri, type Webview } from 'vscode';

export interface PreactPage {
  /** The bundle in `dist` and the id of the root element. */
  readonly name: string;
  readonly title: string;
  readonly subject: string;
}

export function createPreactPage(webview: Webview, extensionUri: Uri, { name, title, subject }: PreactPage): string {
  const script = webview.asWebviewUri(Uri.joinPath(extensionUri, 'dist', `${name}.js`));
  const style = webview.asWebviewUri(Uri.joinPath(extensionUri, 'dist', `${name}.css`));
  const policy = [
    "default-src 'none'",
    `script-src ${webview.cspSource} ${NPM_CDN}`,
    `style-src ${webview.cspSource}`,
    `font-src ${webview.cspSource}`
  ].join('; ');

  return `<!DOCTYPE html>
<html>
  <head>
    <meta charset="utf-8">
    <meta http-equiv="Content-Security-Policy" content="${policy}">
    <meta name="viewport" content="width=device-width, initial-scale=1">
    <title>${title}</title>
    <link rel="stylesheet" href="${style}">
  </head>
  <body>
    <div id="${name}">
      <p class="note">Loading ${subject} from ${NPM_CDN}.</p>
    </div>
    <script type="module" src="${script}"></script>
  </body>
</html>`;
}
