// No native programs: the desktop extension downloads greybel into the toolchain store when the user agrees.
const { execFileSync } = require('node:child_process');
const { mkdtempSync, readdirSync, writeFileSync } = require('node:fs');
const { tmpdir } = require('node:os');
const { join, resolve } = require('node:path');
const { REPOSITORY } = require('greybel-endpoints');

const ROOT = resolve(__dirname, '..');
const VSCE = require.resolve('@vscode/vsce/vsce');
const CONTENT_URL = `${REPOSITORY}/blob/main/apps/ts/greybel-vs`;
const IMAGES_URL = `${REPOSITORY}/raw/main/apps/ts/greybel-vs`;

const SHARED = [
  'README.md',
  'CHANGELOG.md',
  'LICENSE',
  'icon.png',
  'icons/**',
  'snippets.json',
  'themes/grey-hack-color-theme.json',
  'dist/extension.js',
  'dist/extension.browser.js',
  'dist/greyscript.tmLanguage.json',
  'dist/greyscript-signature.tmLanguage.json',
  'dist/greyscriptLanguageConfig.json',
  'dist/api-reference.js',
  'dist/api-reference.wasm',
  'dist/preview.js',
  'dist/preview.wasm',
  'dist/preview.css',
  'dist/script-window.js',
  'dist/script-window.wasm',
  'dist/overview.js',
  'dist/overview.css',
  'dist/setup.js',
  'dist/setup.css',
  'dist/codicon.ttf'
];
const WEB = [
  'dist/daemon-web.js',
  'dist/daemon-web.wasm',
  'dist/lsp-web.js',
  'dist/lsp-web.wasm',
  'dist/runtime-web.js',
  'dist/runtime-web.wasm',
  'dist/world-web.js',
  'dist/world-web.wasm',
  'dist/builder-web.js',
  'dist/builder-web.wasm'
];
const DESKTOP = ['dist/node-worker-scope.js'];

const packageFiles = new Set([...SHARED, ...WEB, ...DESKTOP]);
const extraFiles = readdirSync(join(ROOT, 'dist'))
  .map((file) => `dist/${file}`)
  .filter((file) => !packageFiles.has(file) && !file.endsWith('.map'));

if (extraFiles.length > 0) {
  throw new Error(`dist has files no list of scripts/package.cjs names: ${extraFiles.join(', ')}`);
}

// The prepublish compile deletes out, so the ignore file lives outside the package.
const ignoreFile = join(mkdtempSync(join(tmpdir(), 'greybel-vs-package-')), 'universal.vscodeignore');
writeFileSync(ignoreFile, ['**', ...[...SHARED, ...WEB, ...DESKTOP].map((file) => `!${file}`)].join('\n'));

execFileSync(
  process.execPath,
  [
    VSCE,
    'package',
    '--no-dependencies',
    '--ignoreFile',
    ignoreFile,
    '--baseContentUrl',
    CONTENT_URL,
    '--baseImagesUrl',
    IMAGES_URL
  ],
  {
    cwd: ROOT,
    stdio: 'inherit'
  }
);
