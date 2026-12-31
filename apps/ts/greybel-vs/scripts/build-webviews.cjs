const esbuild = require('esbuild');
const { NPM_CDN } = require('greybel-endpoints');
const { TypeportPackages } = require('./typeport-packages.cjs');

esbuild
  .build({
    entryPoints: {
      preview: './src/preview/webview.ts',
      'script-window': './src/script-window/webview.ts',
      'api-reference': './src/api-reference/webview.ts'
    },
    bundle: true,
    plugins: [TypeportPackages.PLUGIN],
    outdir: 'dist',
    format: 'iife',
    platform: 'browser',
    target: 'ES2022',
    minify: true,
    sourcemap: false,
    loader: { '.ttf': 'file' },
    assetNames: '[name]',
    // The script window's page passes its WebAssembly to `mount`, so the package's `import.meta.url` default is unused.
    logOverride: { 'empty-import-meta': 'silent' }
  })
  .catch((err) => {
    console.error('Failed building the webviews', { err });
    process.exit(1);
  });

const { version: PREACT_VERSION } = require('preact/package.json');

const preactFromJsDelivr = {
  name: 'preact-from-jsdelivr',
  setup(build) {
    build.onResolve({ filter: /^preact(\/hooks|\/jsx-runtime)?$/ }, ({ path }) => ({
      path: `${NPM_CDN}/npm/preact@${PREACT_VERSION}${path.slice('preact'.length)}/+esm`,
      external: true
    }));
  }
};

esbuild
  .build({
    entryPoints: { overview: './src/overview/webview/main.tsx', setup: './src/setup/webview/main.tsx' },
    bundle: true,
    outdir: 'dist',
    format: 'esm',
    platform: 'browser',
    target: 'ES2022',
    minify: true,
    sourcemap: false,
    jsx: 'automatic',
    jsxImportSource: 'preact',
    loader: { '.ttf': 'file' },
    assetNames: '[name]',
    plugins: [TypeportPackages.PLUGIN, preactFromJsDelivr]
  })
  .catch((err) => {
    console.error('Failed building the Overview and the setup page', { err });
    process.exit(1);
  });
