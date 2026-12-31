import { RELEASE_FEED } from 'greybel-endpoints';
import { JsonReader } from '@typeport/typecast-json';

import { ReleaseManifest, type ReleaseAsset } from './greybel-release.generated';
import { ToolchainVersion } from './version';

export class ReleaseFeed {
  static readonly URL = RELEASE_FEED;

  readonly #url: string;
  readonly #version: string;

  constructor(url = ReleaseFeed.URL, version = ToolchainVersion.VERSION) {
    this.#url = url.replace(/\/+$/, '');
    this.#version = version;
  }

  static getTarget(): string {
    const architecture = process.arch === 'arm64' ? 'aarch64' : 'x86_64';

    switch (process.platform) {
      case 'darwin':
        return `${architecture}-apple-darwin`;
      case 'win32':
        return `${architecture}-pc-windows-msvc`;
      default: {
        const report = process.report?.getReport() as { header?: { glibcVersionRuntime?: string } } | undefined;

        return `${architecture}-unknown-linux-${report?.header?.glibcVersionRuntime === undefined ? 'musl' : 'gnu'}`;
      }
    }
  }

  async getDownloadSize(): Promise<number> {
    const manifest = await this.#fetchManifest();
    const target = ReleaseFeed.getTarget();

    return (manifest.assets[target]?.size ?? 0) + (manifest.daemons[target]?.size ?? 0);
  }

  async getDaemonAsset(): Promise<ReleaseAsset> {
    const target = ReleaseFeed.getTarget();
    const asset = (await this.#fetchManifest()).daemons[target];

    if (asset === undefined) throw new Error(`greybel ${this.#version} has no greybel-daemon for ${target}`);

    return asset;
  }

  async #fetchManifest(): Promise<ReleaseManifest> {
    const response = await fetch(`${this.#url}/${this.#version}/release.json`);

    if (response.ok) return ReleaseFeed.#readManifest(await response.text());

    const latestResponse = await fetch(`${this.#url}/latest.json`);

    if (latestResponse.ok) {
      const manifest = ReleaseFeed.#readManifest(await latestResponse.text());

      if (manifest.version === this.#version) return manifest;
    }

    throw new Error(`the release feed has no greybel ${this.#version}`);
  }

  static #readManifest(text: string): ReleaseManifest {
    return ReleaseManifest.readJson(JsonReader.parse(text, { validates: true }));
  }
}
