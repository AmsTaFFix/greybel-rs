import { createWasmCratePlugin } from 'wasm-host';
import { defaultClientConditions, defineConfig } from 'vite';

import { folders } from '../config.ts';

export default defineConfig(({ mode }) => ({
  // The workspace's packages from their sources, built or not.
  resolve: { conditions: ['source', ...defaultClientConditions] },
  plugins: [createWasmCratePlugin({ crates: folders.rust, target: folders.target, test: mode === 'test' })],
  build: {
    outDir: mode === 'test' ? 'dist-test' : 'dist',
    target: 'es2022',
    sourcemap: true,
    lib: {
      entry: 'src/index.ts',
      // The browser tests load one script into a page; packages import the module and share its dependencies.
      formats: mode === 'test' ? ['iife'] : ['es'],
      name: 'greyhackScriptWindowWeb',
      fileName: (format) => (format === 'es' ? 'index.js' : `index.${format}.js`)
    },
    rollupOptions: mode === 'test' ? {} : { external: [/^greybel-io-web/, /^@typeport\//] }
  }
}));
