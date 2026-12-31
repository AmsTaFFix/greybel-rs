const { resolve } = require('node:path');

/** Resolve every runtime from this package so class and symbol identity is consistent within each bundle. */
class TypeportPackages {
  static ROOT = resolve(__dirname, '..');

  static PLUGIN = {
    name: 'typeport-packages',
    setup(build) {
      build.onResolve({ filter: /^@typeport\// }, async (args) => {
        if (args.pluginData === TypeportPackages.ROOT) return undefined;

        const result = await build.resolve(args.path, {
          kind: args.kind,
          resolveDir: TypeportPackages.ROOT,
          pluginData: TypeportPackages.ROOT
        });

        return result.errors.length === 0 ? result : undefined;
      });
    }
  };
}

module.exports = { TypeportPackages };
