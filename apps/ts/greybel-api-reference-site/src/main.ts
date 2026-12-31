import { ReferenceTab, openApiReference } from 'greybel-api-reference-web';
import wasm from 'greybel-api-reference-web/greybel-api-reference-web.wasm?url';
import { LOGO, REPOSITORY } from 'greybel-endpoints';

const EXCLUDED_TAGS = 'excludedTags';

const TAB_METADATA: Readonly<Record<ReferenceTab, { readonly title: string; readonly description: string }>> = {
  [ReferenceTab.Api]: {
    title: 'GreyScript API Reference – Grey Hack Scripting Documentation',
    description:
      'Unofficial GreyScript documentation for Grey Hack: every type and function with signatures, descriptions and runnable examples, and a scripting guide.'
  },
  [ReferenceTab.Guide]: {
    title: 'GreyScript Scripting Guide – Grey Hack Scripting Documentation',
    description:
      'A GreyScript guide for Grey Hack: values, functions, maps and lists, classes, types and the Greybel syntax features, with runnable examples.'
  },
  [ReferenceTab.Libraries]: {
    title: 'Greybel Libraries – Grey Hack Scripting Documentation',
    description:
      "The GreyScript modules Greybel ships: greybel:util, greybel:terminal, greybel:scene and greybel:admin, with every function and type read from the modules' code."
  }
};

class ReferencePage {
  readonly #document: Document;

  constructor(document: Document) {
    this.#document = document;
  }

  open(): void {
    const address = new URL(this.#document.location.href);
    const root = this.#document.getElementById('reference')!;
    const excludedTagsJson = window.localStorage.getItem(EXCLUDED_TAGS);
    const tab =
      Object.values(ReferenceTab).find((each) => each === address.searchParams.get('tab')) ?? ReferenceTab.Api;

    this.#showMetadata(tab);
    root.replaceChildren();
    openApiReference(root, {
      wasm,
      documentationUrl: new URL(address.pathname, address.origin).toString(),
      query: address.searchParams.get('filter') ?? undefined,
      excludedTags: excludedTagsJson === null ? undefined : (JSON.parse(excludedTagsJson) as string[]),
      onExcludedTagsChange: (tags) => window.localStorage.setItem(EXCLUDED_TAGS, JSON.stringify(tags)),
      tab,
      anchor: address.hash === '' ? undefined : decodeURIComponent(address.hash.slice(1)),
      onTabChange: (nextTab) => this.#showTab(nextTab),
      repositoryUrl: REPOSITORY,
      logoUrl: LOGO
    });
  }

  #showTab(tab: ReferenceTab): void {
    const url = new URL(this.#document.location.href);

    if (tab === ReferenceTab.Api) url.searchParams.delete('tab');
    else url.searchParams.set('tab', tab);
    window.history.replaceState(null, '', url);
    this.#showMetadata(tab);
  }

  #showMetadata(tab: ReferenceTab): void {
    const { title, description } = TAB_METADATA[tab];
    const canonical = new URL(this.#document.location.origin);

    if (tab !== ReferenceTab.Api) canonical.searchParams.set('tab', tab);

    this.#document.title = title;
    this.#document.querySelector('meta[name="description"]')?.setAttribute('content', description);
    this.#document.querySelector('meta[property="og:title"]')?.setAttribute('content', title);
    this.#document.querySelector('link[rel="canonical"]')?.setAttribute('href', canonical.toString());
  }
}

new ReferencePage(document).open();
