import { basename } from 'node:path';

import { EndpointHtml } from 'greybel-endpoints';
import { defineConfig } from 'vite';

/** Set by CI: the folder on DigitalOcean Spaces the production build's `.wasm` files are uploaded to. */
const WASM_BASE_URL = process.env.WASM_BASE_URL?.replace(/\/$/, '');

export default defineConfig(({ mode }) => ({
  base: './',
  plugins: [EndpointHtml.createVitePlugin()],
  experimental: {
    renderBuiltUrl: (filename: string) =>
      WASM_BASE_URL !== undefined && mode !== 'test' && filename.endsWith('.wasm')
        ? `${WASM_BASE_URL}/${basename(filename)}`
        : { relative: true }
  },
  envPrefix: ['VITE_', 'EDITOR_SERVICE_URL'],
  // Resolve each runtime once so class and symbol identity is consistent across packages.
  resolve: {
    dedupe: [
      '@typeport/duplex-channel',
      '@typeport/duplex-client',
      '@typeport/duplex-client-driver-worker',
      '@typeport/duplex-core',
      '@typeport/duplex-provider',
      '@typeport/duplex-provider-driver-worker',
      '@typeport/duplex-transport',
      '@typeport/typecast-binary',
      '@typeport/typecast-json',
      '@typeport/typedef-core'
    ]
  },
  build: {
    outDir: mode === 'test' ? 'dist-test' : 'dist',
    target: 'es2022',
    sourcemap: true
  },
  worker: {
    format: 'es'
  }
}));
