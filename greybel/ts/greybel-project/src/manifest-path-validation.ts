import type { BuildSettings, Manifest, VariableSettings } from './greybel.generated.js';
import { ManifestError } from './manifest-error.js';
import { ProfileChain } from './profile-chain.js';

/** Project files must work across operating systems. */
export class ManifestPathValidation {
  readonly #manifest: Manifest;

  constructor(manifest: Manifest) {
    this.#manifest = manifest;
  }

  verify(): void {
    ManifestPathValidation.#verifyManifest(this.#manifest, '');

    for (const name of Object.keys(this.#manifest.profiles)) {
      ManifestPathValidation.#verifyManifest(new ProfileChain(this.#manifest, name).apply(), `profiles.${name}.`);
    }
  }

  static #verifyManifest(manifest: Manifest, prefix: string): void {
    if (prefix === '') {
      ManifestPathValidation.#verifyPaths('entries', manifest.entries);
      ManifestPathValidation.#verifyPath('exclude', manifest.exclude);
    }

    ManifestPathValidation.#verifyBuild(manifest.build, prefix);
    ManifestPathValidation.#verifyVariables(manifest.run.variables, `${prefix}run.variables`);
  }

  static #verifyBuild(build: BuildSettings, prefix: string): void {
    ManifestPathValidation.#verifyPath(`${prefix}build.output`, build.output);

    if (build.outputName !== null) ManifestPathValidation.#verifyPath(`${prefix}build.outputName`, build.outputName);

    ManifestPathValidation.#verifyPaths(`${prefix}build.assets.files`, build.assets.files);
    ManifestPathValidation.#verifyPaths(`${prefix}build.assets.exclude`, build.assets.exclude);

    if (build.assets.bundle !== undefined) {
      ManifestPathValidation.#verifyPath(`${prefix}build.assets.bundle.module`, build.assets.bundle.module);
    }

    build.pack.forEach((pack, index) => {
      const field = `${prefix}build.pack[${index}]`;

      ManifestPathValidation.#verifyPaths(`${field}.files`, pack.files);
      ManifestPathValidation.#verifyPath(`${field}.palette`, pack.palette);
      ManifestPathValidation.#verifyPath(`${field}.output`, pack.output);
      ManifestPathValidation.#verifyPath(`${field}.module`, pack.module);
    });

    ManifestPathValidation.#verifyVariables(build.variables, `${prefix}build.variables`);
  }

  static #verifyVariables(variables: VariableSettings, field: string): void {
    ManifestPathValidation.#verifyPaths(`${field}.files`, variables.files);
  }

  static #verifyPaths(field: string, paths: string[]): void {
    paths.forEach((path, index) => ManifestPathValidation.#verifyPath(`${field}[${index}]`, path));
  }

  static #verifyPath(field: string, path: string): void {
    if (path.includes('\\')) {
      throw new ManifestError(`${field} "${path}": greybel.json paths are separated by "/", also on Windows`);
    }

    if (/^[A-Za-z]:/.test(path)) {
      throw new ManifestError(
        `${field} "${path}": greybel.json paths are relative to the project folder, without a drive letter`
      );
    }
  }
}
