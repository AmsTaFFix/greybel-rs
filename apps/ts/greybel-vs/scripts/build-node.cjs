const esbuild = require('esbuild');
const dotenv = require('dotenv');
const { readFileSync } = require('node:fs');
const { resolve } = require('node:path');
const { ToolchainName } = require('./toolchain-name.cjs');
const { TypeportPackages } = require('./typeport-packages.cjs');
// `--test` builds the desktop tests' extension with the values of .env.test over .env.
const readEnv = (name) => dotenv.parse(readFileSync(resolve(__dirname, '..', name)));
const environment = { ...readEnv('.env'), ...(process.argv.includes('--test') ? readEnv('.env.test') : {}) };

const build = async () => {
  try {
    await esbuild.build({
      entryPoints: ['./out/extension.js'],
      bundle: true,
      plugins: [TypeportPackages.PLUGIN],
      outfile: 'dist/extension.js',
      globalName: 'greyscript',
      sourcemap: false,
      minify: true,
      minifyWhitespace: true,
      minifyIdentifiers: true,
      minifySyntax: true,
      target: 'ESNext',
      platform: 'node',
      // ES modules first: jsonc-parser's CommonJS build loads its parts with requires esbuild can't follow.
      mainFields: ['module', 'main'],
      format: 'cjs',
      treeShaking: true,
      external: ['vscode'],
      define: {
        'process.env.NODE_ENV': '"production"',
        'process.env.GREYBEL_TOOLCHAIN_NAME': JSON.stringify(ToolchainName.read()),
        ...Object.entries(environment).reduce((result, [key, value]) => {
          result[`process.env.${key}`] = JSON.stringify(process.env[key] ?? value);
          return result;
        }, {})
      }
    });
    await esbuild.build({
      entryPoints: ['./out/daemon/web-assembly/node-worker-scope.js'],
      bundle: true,
      plugins: [TypeportPackages.PLUGIN],
      outfile: 'dist/node-worker-scope.js',
      minify: true,
      target: 'ESNext',
      platform: 'node',
      format: 'cjs'
    });
  } catch (err) {
    console.error('Failed building project', { err });
    process.exit(1);
  }
};

build();
