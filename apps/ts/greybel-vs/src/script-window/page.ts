import { Uri, type Webview } from 'vscode';

const SCRIPT = 'dist/script-window.js';
const WASM = 'dist/script-window.wasm';

/** The core uses Grey Hack's default theme regardless of the VS Code theme. */
export function createScriptWindowPage(webview: Webview, extensionUri: Uri, title: string): string {
  const script = webview.asWebviewUri(Uri.joinPath(extensionUri, SCRIPT));
  const wasm = webview.asWebviewUri(Uri.joinPath(extensionUri, WASM));
  const policy = [
    "default-src 'none'",
    `script-src ${webview.cspSource} 'wasm-unsafe-eval'`,
    `connect-src ${webview.cspSource}`,
    `style-src ${webview.cspSource} 'unsafe-inline'`,
    `font-src ${webview.cspSource}`
  ].join('; ');

  return `<!DOCTYPE html>
<html>
  <head>
    <meta charset="utf-8">
    <meta http-equiv="Content-Security-Policy" content="${policy}">
    <meta name="viewport" content="width=device-width, initial-scale=1">
    <title>${escapeHtml(title)}</title>
    <style>
      html, body { margin: 0; padding: 0; height: 100%; }
      body { display: flex; overflow: auto; background: #161616; }
      #window { margin: auto; }
      .render-failure { margin: 8px; color: #00f0dd; font: 14px monospace; }
    </style>
  </head>
  <body>
    <div id="window"></div>
    <script src="${script}" data-wasm="${wasm}"></script>
  </body>
</html>`;
}

function escapeHtml(text: string): string {
  return text.replace(/[&<>"']/g, (character) => `&#${character.charCodeAt(0)};`);
}
