const { copyFileSync } = require('node:fs');
const { resolve } = require('node:path');

const ROOT = resolve(__dirname, '..');
const MODULES = resolve(ROOT, 'node_modules');
const DIST = resolve(ROOT, 'dist');

const ASSETS = [
  ['greyscript-textmate/dist/greyscript.tmLanguage.json', 'greyscript.tmLanguage.json'],
  ['greyscript-textmate/dist/greyscript-signature.tmLanguage.json', 'greyscript-signature.tmLanguage.json'],
  ['greyscript-textmate/dist/greyscriptLanguageConfig.json', 'greyscriptLanguageConfig.json'],
  ['greybel-lsp-web/dist/worker.js', 'lsp-web.js'],
  ['greybel-lsp-web/dist/greybel-lsp-web.wasm', 'lsp-web.wasm'],
  ['greybel-daemon-web/dist/index.js', 'daemon-web.js'],
  ['greybel-daemon-web/dist/greybel-daemon-web.wasm', 'daemon-web.wasm'],
  ['greybel-runtime-web/dist/index.js', 'runtime-web.js'],
  ['greybel-runtime-web/dist/greybel-runtime-web.wasm', 'runtime-web.wasm'],
  ['greyhack-world-operations-web/dist/index.js', 'world-web.js'],
  ['greyhack-world-operations-web/dist/greyhack-world-operations-web.wasm', 'world-web.wasm'],
  ['greybel-builder-web/dist/index.js', 'builder-web.js'],
  ['greybel-builder-web/dist/greybel-builder-web.wasm', 'builder-web.wasm'],
  ['greyhack-terminal-web/dist/greyhack-terminal-web.wasm', 'preview.wasm'],
  ['greyhack-script-window-web/dist/greyhack-script-window-web.wasm', 'script-window.wasm'],
  ['greybel-api-reference-web/dist/greybel-api-reference-web.wasm', 'api-reference.wasm']
];

for (const [source, target] of ASSETS) {
  copyFileSync(resolve(MODULES, source), resolve(DIST, target));
}
