import { BODY } from '@typeport/typedef-core';

import { Manifest, type Profile } from './greybel.generated.js';
import { ProfileError } from './manifest-error.js';
import { ManifestText } from './manifest-text.js';

/** Struct settings change by field, records by key; other values, lists included, replace. */
export class ProfileChain {
  readonly #manifest: Manifest;
  readonly #name: string;

  constructor(manifest: Manifest, name: string) {
    this.#manifest = manifest;
    this.#name = name;
  }

  /** Throws a `ProfileError`. */
  apply(): Manifest {
    let build = this.#manifest.build;
    let run = this.#manifest.run;

    for (const profile of this.#getProfiles()) {
      build = profile.build?.apply(build) ?? build;
      run = profile.run?.apply(run) ?? run;
    }

    return ManifestText.normalize(new Manifest({ ...this.#manifest[BODY], build, run }));
  }

  /** Checks the chain exists and has no cycle; throws a `ProfileError`. */
  verify(): void {
    this.#getProfiles();
  }

  #getProfiles(): Profile[] {
    const profiles = this.#manifest.profiles;
    const names: string[] = [];
    let next: string | null = this.#name;

    while (next !== null) {
      if (names.includes(next)) {
        throw new ProfileError(`the profiles extend each other in a cycle: ${[...names, next].join(' -> ')}`);
      }

      const profile: Profile | undefined = profiles[next];

      if (profile === undefined) throw new ProfileError(`the project has no profile "${next}"`);
      names.push(next);
      next = profile.extends;
    }

    return names.reverse().map((current) => profiles[current]!);
  }
}
