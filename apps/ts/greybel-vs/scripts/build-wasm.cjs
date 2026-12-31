// The web tests run the packages from dist, so all of them are built to avoid testing a stale build.
const { execFileSync } = require('node:child_process');
const { resolve } = require('node:path');

const PACKAGES = resolve(__dirname, '../../../../greybel/ts');
const WASM_PACKAGES = [
  'greybel-lsp-web',
  'greybel-daemon-web',
  'greybel-runtime-web',
  'greyhack-world-operations-web',
  'greybel-builder-web',
  'greyhack-terminal-web',
  'greyhack-script-window-web',
  'greybel-api-reference-web'
];

for (const name of WASM_PACKAGES) {
  execFileSync('pnpm', ['--dir', resolve(PACKAGES, name), 'build'], {
    stdio: 'inherit',
    shell: process.platform === 'win32'
  });
}
