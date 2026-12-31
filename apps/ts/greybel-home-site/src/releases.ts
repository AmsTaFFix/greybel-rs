import { GITHUB_REPOSITORY, MARKETPLACE_PAGE, OPEN_VSX_PAGE } from 'greybel-endpoints';

export interface GitHubRelease {
  readonly tag_name: string;
  readonly html_url: string;
  readonly published_at: string | null;
  readonly draft: boolean;
  readonly prerelease: boolean;
  /** Rendered and sanitized by GitHub. */
  readonly body_html?: string;
}

/** Releases are tagged `<tagPrefix>/v<version>`. */
export interface Product {
  readonly tagPrefix: string;
  readonly title: string;
  readonly description: string;
  readonly links: readonly { readonly label: string; readonly url: string }[];
}

export interface ProductRelease {
  readonly product: Product;
  readonly version: string;
  readonly url: string;
  readonly date: Date | null;
  readonly notesHtml: string;
}

export const PRODUCTS: readonly Product[] = [
  {
    tagPrefix: 'greybel-vs',
    title: 'VS Code extension',
    description:
      'Highlighting, completion, diagnostics, a debugger, builds and Grey Hack import in VS Code, also in VS Code for the Web.',
    links: [
      { label: 'Marketplace', url: MARKETPLACE_PAGE },
      { label: 'Open VSX', url: OPEN_VSX_PAGE }
    ]
  },
  {
    tagPrefix: 'greybel',
    title: 'Greybel command line',
    description:
      'Builds, runs and debugs GreyScript, imports into Grey Hack, sets up the game and serves MCP tools for AI agents.',
    links: []
  },
  {
    tagPrefix: 'greybel-lsp',
    title: 'Language server',
    description: 'The GreyScript language server for editors other than VS Code.',
    links: []
  },
  {
    tagPrefix: 'greyhack-setup-wizard',
    title: 'Setup wizard',
    description: 'Installs BepInEx, the message hook and its port in Grey Hack, in a window.',
    links: []
  },
  {
    tagPrefix: 'greyhack-message-hook',
    title: 'Message hook',
    description: 'The BepInEx plugin that connects Greybel to Grey Hack.',
    links: []
  }
];

export class ReleaseFeed {
  static readonly #CACHE_KEY = 'greybel-home-site:releases';
  static readonly #CACHE_TIME = 10 * 60 * 1000;

  readonly #storage: Storage;
  readonly #fetch: typeof fetch;

  constructor(storage: Storage = window.sessionStorage, fetcher: typeof fetch = window.fetch.bind(window)) {
    this.#storage = storage;
    this.#fetch = fetcher;
  }

  async load(): Promise<ProductRelease[]> {
    const releases = this.#readCache() ?? (await this.#download());

    return PRODUCTS.flatMap((product) => {
      const release = releases.find(
        (candidate) =>
          !candidate.draft && !candidate.prerelease && candidate.tag_name.startsWith(`${product.tagPrefix}/v`)
      );

      if (release === undefined) return [];

      return [
        {
          product,
          version: release.tag_name.slice(product.tagPrefix.length + 2),
          url: release.html_url,
          date: release.published_at === null ? null : new Date(release.published_at),
          notesHtml: release.body_html ?? ''
        }
      ];
    });
  }

  /** GitHub lists releases newest first. */
  async #download(): Promise<GitHubRelease[]> {
    const response = await this.#fetch(`https://api.github.com/repos/${GITHUB_REPOSITORY}/releases?per_page=50`, {
      headers: { Accept: 'application/vnd.github.html+json' }
    });

    if (!response.ok) throw new Error(`GitHub responded with HTTP ${response.status}`);

    const releases = (await response.json()) as GitHubRelease[];

    this.#storage.setItem(ReleaseFeed.#CACHE_KEY, JSON.stringify({ time: Date.now(), releases }));

    return releases;
  }

  #readCache(): GitHubRelease[] | null {
    const text = this.#storage.getItem(ReleaseFeed.#CACHE_KEY);

    if (text === null) return null;

    const cache = JSON.parse(text) as { time: number; releases: GitHubRelease[] };

    return Date.now() - cache.time < ReleaseFeed.#CACHE_TIME ? cache.releases : null;
  }
}
