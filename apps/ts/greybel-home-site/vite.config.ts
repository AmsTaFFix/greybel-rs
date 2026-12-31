import { EndpointHtml } from 'greybel-endpoints';
import { defineConfig } from 'vite';

export default defineConfig(({ mode }) => ({
  base: './',
  plugins: [EndpointHtml.createVitePlugin()],
  build: {
    outDir: mode === 'test' ? 'dist-test' : 'dist',
    target: 'es2022',
    sourcemap: true
  }
}));
