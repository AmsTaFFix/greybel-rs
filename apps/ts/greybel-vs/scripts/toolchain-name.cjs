// Must match greybel-toolchain's build script.
const { execFileSync } = require('node:child_process');
const { readFileSync } = require('node:fs');
const { resolve } = require('node:path');

class ToolchainName {
  static DEVELOPMENT_PREFIX = 'dev/';
  static #REPOSITORY = resolve(__dirname, '../../../..');
  static #UNKNOWN_CHECKOUT = 'unknown';

  /** `branch` is `git rev-parse --abbrev-ref HEAD`, which is `HEAD` on a detached HEAD; `commit` then names it. */
  static create({ releaseVersion, branch, commit }) {
    if (releaseVersion !== undefined) return releaseVersion;

    const checkout = (branch === 'HEAD' ? commit : branch)?.replace(/[^A-Za-z0-9._-]/g, '-');
    const isValid = checkout !== undefined && checkout !== '' && checkout !== '.' && checkout !== '..';

    return `${ToolchainName.DEVELOPMENT_PREFIX}${isValid ? checkout : ToolchainName.#UNKNOWN_CHECKOUT}`;
  }

  static read() {
    const isRelease = (process.env.GREYBEL_RELEASE_BUILD ?? '') !== '';
    const branch = ToolchainName.#runGit(['rev-parse', '--abbrev-ref', 'HEAD']);

    return ToolchainName.create({
      releaseVersion: isRelease ? ToolchainName.#readReleaseVersion() : undefined,
      branch,
      commit: branch === 'HEAD' ? ToolchainName.#runGit(['rev-parse', '--short', 'HEAD']) : undefined
    });
  }

  static #readReleaseVersion() {
    return readFileSync(resolve(ToolchainName.#REPOSITORY, 'apps/rs/greybel-cli/Cargo.toml'), 'utf8').match(
      /^version = "([^"]+)"/m
    )[1];
  }

  static #runGit(args) {
    try {
      const output = execFileSync('git', args, {
        cwd: ToolchainName.#REPOSITORY,
        encoding: 'utf8',
        stdio: ['ignore', 'pipe', 'ignore']
      }).trim();

      return output === '' ? undefined : output;
    } catch {
      return undefined;
    }
  }
}

module.exports = { ToolchainName };
