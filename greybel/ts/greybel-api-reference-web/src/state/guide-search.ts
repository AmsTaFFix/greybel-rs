import type { ChapterStructure } from '../components/chapter.js';

export interface GuideVisibility {
  readonly hiddenChapters: ReadonlySet<string>;
  readonly hiddenParts: ReadonlySet<string>;
}

export const GUIDE_VISIBLE: GuideVisibility = { hiddenChapters: new Set(), hiddenParts: new Set() };

export class GuideSearch {
  readonly #structures: readonly ChapterStructure[];

  constructor(structures: readonly ChapterStructure[]) {
    this.#structures = structures;
  }

  getVisibility(query: string): GuideVisibility {
    const words = query
      .toLowerCase()
      .split(/\s+/)
      .filter((word) => word !== '');

    if (words.length === 0) return GUIDE_VISIBLE;

    const hiddenChapters = new Set<string>();
    const hiddenParts = new Set<string>();
    const containsAll = (text: string) => words.every((word) => text.includes(word));

    for (const structure of this.#structures) {
      if (containsAll(structure.leadText)) continue;

      const title = structure.title.toLowerCase();
      const partsWithoutMatch = structure.parts.filter((part) => !containsAll(`${title}\n${part.text}`));

      for (const part of partsWithoutMatch) hiddenParts.add(part.anchor);
      if (partsWithoutMatch.length !== structure.parts.length) continue;
      hiddenChapters.add(structure.anchor);
    }

    return { hiddenChapters, hiddenParts };
  }
}
