import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

import { defineConfig, type Plugin } from 'vite';

const WASM = fileURLToPath(
  new URL('../greyhack-script-window-web/dist/greyhack-script-window-web.wasm', import.meta.url)
);

function emitWasm(): Plugin {
  return {
    name: 'greyhack-script-window-page:wasm',
    generateBundle() {
      this.emitFile({ type: 'asset', fileName: 'window.wasm', source: readFileSync(WASM) });
    }
  };
}

// greybel-cli embeds `dist` as it is: index.html, page.js and window.wasm, under fixed names.
export default defineConfig({
  base: './',
  plugins: [emitWasm()],
  build: {
    target: 'es2022',
    assetsInlineLimit: 0,
    modulePreload: false,
    rollupOptions: {
      output: { entryFileNames: 'page.js', chunkFileNames: '[name].js', assetFileNames: '[name][extname]' }
    }
  }
});
