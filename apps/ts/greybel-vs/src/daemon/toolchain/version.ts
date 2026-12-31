import { ToolchainRequest } from 'greybel-daemon-client/web';

export class ToolchainVersion {
  /** Matches scripts/toolchain-name.cjs. */
  static readonly VERSION: string = process.env.GREYBEL_TOOLCHAIN_NAME ?? ToolchainVersion.#throwUnnamedBuild();
  /** greybel-toolchain's `ToolchainName::DEVELOPMENT_PREFIX`. */
  static readonly DEVELOPMENT_PREFIX = 'dev/';

  static isDevelopment(version = ToolchainVersion.VERSION): boolean {
    return version.startsWith(ToolchainVersion.DEVELOPMENT_PREFIX);
  }

  /**
   * A release accepts a newer version of the same minor for 0.x; a development build only itself. A protocol major
   * without a migration from its predecessor ships only outside this range (protocols/README.md, Versions).
   */
  static createRequest(version = ToolchainVersion.VERSION): ToolchainRequest {
    return new ToolchainRequest({
      version,
      requirement: ToolchainVersion.isDevelopment(version) ? undefined : `^${version}`
    });
  }

  static describeBuild(version = ToolchainVersion.VERSION): string {
    return `greybel ${version} is a development build and isn't installed: run \`make install-toolchain\` in its checkout.`;
  }

  static #throwUnnamedBuild(): never {
    throw new Error('the build defines no GREYBEL_TOOLCHAIN_NAME');
  }
}
