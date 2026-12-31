import { BODY } from '@typeport/typedef-core';
import { JsonDecodeError, JsonReader, JsonValidationError, JsonWriter } from '@typeport/typecast-json';

import { BuildSettings, Manifest } from './greybel.generated.js';
import { ManifestError, ProfileError } from './manifest-error.js';
import { ManifestPathValidation } from './manifest-path-validation.js';
import { ProfileChain } from './profile-chain.js';

export class ManifestText {
  readonly #text: string;

  constructor(text: string) {
    this.#text = text;
  }

  /** Validates and normalizes; throws a `ManifestError` at the line and column of the problem. */
  read(): Manifest {
    const reader = JsonReader.parse(this.#text, { validates: true, rejectsUnknownFields: true });
    let manifest: Manifest;

    try {
      manifest = Manifest.readJson(reader);
    } catch (error) {
      if (error instanceof JsonDecodeError || error instanceof JsonValidationError) {
        throw new ManifestError(error.message, error.location.line, error.location.column);
      }

      throw error;
    }

    try {
      for (const name of Object.keys(manifest.profiles)) new ProfileChain(manifest, name).verify();
    } catch (error) {
      if (error instanceof ProfileError) throw new ManifestError(error.message);

      throw error;
    }

    new ManifestPathValidation(manifest).verify();

    return ManifestText.normalize(manifest);
  }

  static write(manifest: Manifest): string {
    const writer = new JsonWriter();

    manifest.writeJson(writer);

    return writer.getText();
  }

  static normalize(manifest: Manifest): Manifest {
    const { outputName } = manifest.build;

    return new Manifest({
      ...manifest[BODY],
      extensions: manifest.extensions
        .map((extension) => extension.trim().replace(/^\.+/, ''))
        .filter((extension) => extension !== ''),
      build: new BuildSettings({
        ...manifest.build[BODY],
        outputName: outputName === null || outputName.trim() === '' ? null : outputName
      })
    });
  }
}
