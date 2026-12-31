import { Uri, type Webview } from 'vscode';

const SCRIPT = 'dist/preview.js';
const STYLE = 'dist/preview.css';
const WASM = 'dist/preview.wasm';

const TERMINAL_ICON = `<svg class="window-icon" viewBox="0 0 48 43" aria-hidden="true">
  <rect x="2" y="2" width="44" height="39" rx="5" fill="none" stroke="currentColor" stroke-width="4"/>
  <path d="M11 13l8 8-8 8" fill="none" stroke="currentColor" stroke-width="4" stroke-linecap="square"/>
  <path d="M24 30h12" stroke="currentColor" stroke-width="4"/>
</svg>`;

/** Matches Grey Hack's default terminal theme (TextFiles/DefaultTheme) and its window prefab layout. */
export function createPreviewPage(webview: Webview, extensionUri: Uri): string {
  const script = webview.asWebviewUri(Uri.joinPath(extensionUri, SCRIPT));
  const style = webview.asWebviewUri(Uri.joinPath(extensionUri, STYLE));
  const wasm = webview.asWebviewUri(Uri.joinPath(extensionUri, WASM));
  const policy = [
    "default-src 'none'",
    `script-src ${webview.cspSource} 'wasm-unsafe-eval'`,
    `connect-src ${webview.cspSource}`,

    'worker-src blob:',
    `style-src ${webview.cspSource} 'unsafe-inline'`,
    `font-src ${webview.cspSource}`
  ].join('; ');

  return `<!DOCTYPE html>
<html>
  <head>
    <meta charset="utf-8">
    <meta http-equiv="Content-Security-Policy" content="${policy}">
    <meta name="viewport" content="width=device-width, initial-scale=1">
    <title>Grey Hack Output Preview</title>
    <link rel="stylesheet" href="${style}">
    <style>
      html, body { margin: 0; padding: 0; height: 100%; overflow: hidden; background: var(--vscode-editor-background, #1e1e1e); }
      .window {
        position: absolute;
        inset: 10px;
        display: flex;
        flex-direction: column;
        overflow: hidden;
        border: 1px solid #000;
        border-radius: 12px;
        background: #363636;
        box-shadow: 0 0 8px 2px #222222;
      }
      .title-bar {
        position: relative;
        flex: none;
        height: 35px;
        background: linear-gradient(#1c1c1c, #161616);
        color: #ffffff;
        font: 16px Rubik, system-ui, -apple-system, 'Segoe UI', sans-serif;
        user-select: none;
      }
      .window-icon {
        position: absolute;
        top: 5.5px;
        left: 7px;
        width: 30px;
        height: 24px;
        color: #00b1a3;
      }
      .window-title {
        position: absolute;
        top: 0;
        right: 92px;
        bottom: 0;
        left: 35px;
        display: flex;
        align-items: center;
        overflow: hidden;
        white-space: nowrap;
      }
      .source-picker {
        position: relative;
        display: flex;
        align-items: center;
        gap: 6px;
        max-width: 100%;
        height: 26px;
        padding: 0 6px;
        border-radius: 4px;
      }
      #window-title-text { overflow: hidden; text-overflow: ellipsis; }
      .source-chevron { display: none; font-size: 12px; }
      #window-source { display: none; }
      .source-picker.has-choices .source-chevron { display: block; }
      .source-picker.has-choices #window-source {
        position: absolute;
        inset: 0;
        display: block;
        width: 100%;
        opacity: 0;
        cursor: pointer;
      }
      .source-picker.has-choices:hover, .source-picker:has(#window-source:focus-visible) { background: #306460; }
      #window-source option { color: #ffffff; background: #1a1a1a; }
      .window-buttons {
        position: absolute;
        top: 3.5px;
        right: 5px;
        display: flex;
        gap: 2px;
        color: #e9e9e9;
      }
      .window-buttons span {
        position: relative;
        width: 28px;
        height: 28px;
        border-radius: 4px;
      }
      .minimize::after {
        position: absolute;
        bottom: 9px;
        left: 10px;
        width: 8.5px;
        height: 1.5px;
        background: currentColor;
        content: '';
      }
      .maximize::after {
        position: absolute;
        top: 9px;
        left: 9px;
        width: 7.5px;
        height: 7.5px;
        border: 1.5px solid currentColor;
        content: '';
      }
      .close {
        font: 14px 'Liberation Sans', Arial, sans-serif;
        line-height: 28px;
        text-align: center;
      }
      .terminal-frame {
        flex: 1;
        min-height: 0;
        margin: 16px;
        overflow: hidden;
        border-radius: 4px;
        background: #04081a;
      }
      #terminal { display: block; width: 100%; height: 100%; }
      .render-failure { margin: 8px; color: #00f0dd; font: 14px monospace; }
    </style>
  </head>
  <body>
    <div class="window">
      <div class="title-bar">
        ${TERMINAL_ICON}
        <div class="window-title">
          <span class="source-picker" id="source-picker">
            <span id="window-title-text">Terminal</span>
            <span class="source-chevron" aria-hidden="true">▾</span>
            <select id="window-source" aria-label="Output source"></select>
          </span>
        </div>
        <div class="window-buttons" aria-hidden="true">
          <span class="minimize"></span>
          <span class="maximize"></span>
          <span class="close">X</span>
        </div>
      </div>
      <div class="terminal-frame">
        <canvas id="terminal"></canvas>
      </div>
    </div>
    <script src="${script}" data-wasm="${wasm}"></script>
  </body>
</html>`;
}
