import { fileURLToPath } from 'node:url';

import { createWasmCratePlugin } from 'wasm-host';
import { defineConfig } from 'vite';

import { folders } from '../config.ts';

export default defineConfig(({ mode }) => ({
  resolve: { alias: { 'text-mesh-shaders': fileURLToPath(folders.shaders) } },
  worker: {
    format: 'iife',
    plugins: () => [createWasmCratePlugin({ crates: folders.rust, target: folders.target, test: mode === 'test' })]
  },
  build: {
    outDir: mode === 'test' ? 'dist-test' : 'dist',
    target: 'es2022',
    sourcemap: true,
    lib: {
      entry: 'src/index.ts',
      // The tests load one script into a page; packages import the module and share its dependencies, so a page
      // that passes its own duplex transport to `openTerminal` uses the same duplex classes.
      formats: mode === 'test' ? ['iife'] : ['es'],
      name: 'greyhackTerminalWeb',
      fileName: (format) => (format === 'es' ? 'index.js' : `index.${format}.js`)
    },
    rollupOptions: mode === 'test' ? {} : { external: [/^@typeport\//, /^greybel-io-web/] }
  }
}));
