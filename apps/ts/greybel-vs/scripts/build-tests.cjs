const esbuild = require('esbuild');
const { polyfillNode } = require('esbuild-plugin-polyfill-node');
const { ToolchainName } = require('./toolchain-name.cjs');
const { TypeportPackages } = require('./typeport-packages.cjs');

/** The stream drivers have no browser export. */
const EMPTY_STREAM_DRIVERS = {
  name: 'empty-stream-drivers',
  setup(build) {
    build.onResolve({ filter: /^@typeport\/duplex-(client|provider)-driver-stream$/ }, ({ path }) => ({
      path,
      namespace: 'empty-stream-driver'
    }));
    build.onLoad({ filter: /.*/, namespace: 'empty-stream-driver' }, () => ({ contents: 'module.exports = {};' }));
  }
};

const shared = {
  bundle: true,
  plugins: [TypeportPackages.PLUGIN],
  format: 'cjs',
  target: 'ES2022',
  sourcemap: true,
  external: ['vscode'],
  define: { 'process.env.GREYBEL_TOOLCHAIN_NAME': JSON.stringify(ToolchainName.read()) }
};

Promise.all([
  esbuild.build({
    ...shared,
    entryPoints: [
      './test/e2e/activation.test.ts',
      './test/e2e/language-client.test.ts',
      './test/e2e/manifest.test.ts',
      './test/e2e/preview.test.ts',
      './test/e2e/preview-sources.test.ts',
      './test/e2e/api-reference.test.ts',
      './test/e2e/debug.test.ts',
      './test/e2e/invalid-manifest.test.ts',
      './test/e2e/build.test.ts',
      './test/e2e/daemon.test.ts',
      './test/e2e/startup-end.test.ts',
      './test/e2e/doctor.test.ts',
      './test/e2e/jobs.test.ts',
      './test/e2e/profiler.test.ts',
      './test/e2e/project.test.ts',
      './test/e2e/setup.test.ts',
      './test/e2e/share.test.ts',
      './test/e2e/terminal.test.ts',
      './test/e2e/terminal-extension.test.ts',
      './test/e2e/run-features.test.ts',
      './test/e2e/script-window.test.ts',
      './test/e2e/toolchain.test.ts',
      './test/e2e/world.test.ts'
    ],
    outdir: 'out/test/desktop',
    platform: 'node'
  }),
  esbuild.build({
    ...shared,
    entryPoints: ['./test/e2e/support/web.ts'],
    outfile: 'out/test/web/index.js',
    platform: 'browser',
    // Web tests import but do not run the Node worker factory and the daemon connection over TCP.
    plugins: [
      EMPTY_STREAM_DRIVERS,
      TypeportPackages.PLUGIN,
      polyfillNode({ globals: { process: true }, polyfills: { worker_threads: 'empty' } })
    ]
  })
]).catch((err) => {
  console.error('Failed building the tests', { err });
  process.exit(1);
});
