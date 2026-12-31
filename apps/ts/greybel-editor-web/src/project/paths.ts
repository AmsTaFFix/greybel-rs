import { ManifestText } from 'greybel-project';
import picomatch from 'picomatch';
import { URI } from 'vscode-uri';

import { MANIFEST_PATH } from './content.js';

interface AssetPattern {
  readonly includes: (path: string) => boolean;
  readonly excludes: (path: string) => boolean;
}

export class PathResolver {
  readonly #root = URI.file('/');
  readonly #assetPatterns = new Map<string, AssetPattern>();

  get rootUri(): string {
    return this.#root.toString();
  }

  resolveUri(path: string): string {
    return URI.file(`/${path}`).toString();
  }

  resolvePath(uri: string): string | undefined {
    let target: URI;

    try {
      target = URI.parse(uri, true);
    } catch {
      return undefined;
    }

    if (target.scheme !== this.#root.scheme || target.authority !== '' || !target.path.startsWith('/')) {
      return undefined;
    }

    return target.path.slice(1);
  }

  findProblem(path: string): string | undefined {
    if (path === '') return 'A file needs a name.';
    if (path.startsWith('/') || path.endsWith('/')) return 'A path neither starts nor ends with a slash.';

    const segments = path.split('/');

    if (segments.some((segment) => segment === '' || segment === '.' || segment === '..')) {
      return 'A path has no empty, "." or ".." folder.';
    }

    if (!this.isProjectFile(path)) {
      return `${path} isn't a script: scripts end in .src, .gs or .ms; other files are ${MANIFEST_PATH}, .env files and assets matching build.assets.files of ${MANIFEST_PATH}.`;
    }

    return undefined;
  }

  normalize(text: string): string {
    return text.trim().replaceAll('\\', '/');
  }

  isProjectFile(path: string): boolean {
    return /\.(src|gs|ms|env)$/.test(path) || this.isManifest(path) || this.isAsset(path);
  }

  isScript(path: string): boolean {
    return /\.(src|gs|ms)$/.test(path);
  }

  isAsset(path: string): boolean {
    for (const [folder, pattern] of this.#assetPatterns) {
      if (!path.startsWith(folder)) continue;

      const relative = path.slice(folder.length);

      if (pattern.includes(relative) && !pattern.excludes(relative)) return true;
    }

    return false;
  }

  updateAssetPatterns(manifestPath: string, text: string | undefined): void {
    const folder = manifestPath.slice(0, manifestPath.length - MANIFEST_PATH.length);

    if (text === undefined) {
      this.#assetPatterns.delete(folder);

      return;
    }

    let assets;

    try {
      assets = new ManifestText(text).read().build.assets;
    } catch {
      return;
    }

    if (assets.files.length === 0) {
      this.#assetPatterns.delete(folder);

      return;
    }

    this.#assetPatterns.set(folder, {
      includes: picomatch([...assets.files]),
      excludes: assets.exclude.length === 0 ? () => false : picomatch([...assets.exclude])
    });
  }

  isManifest(path: string): boolean {
    return path === MANIFEST_PATH || path.endsWith(`/${MANIFEST_PATH}`);
  }
}
