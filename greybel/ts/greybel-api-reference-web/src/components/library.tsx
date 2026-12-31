import { Link, type Entry, type Section } from '../api-reference.client.generated.js';
import type { Visibility } from '../state/api-search.js';
import { LinkTo } from './link.js';
import { SectionView } from './section.js';

const NONE: ReadonlySet<string> = new Set();

export class LibraryPage {
  readonly entry: Entry;

  readonly types: readonly Entry[];

  constructor(entry: Entry, types: readonly Entry[]) {
    this.entry = entry;
    this.types = types;
  }

  static group(entries: readonly Entry[]): LibraryPage[] {
    const pages = entries.filter((entry) => entry.module === undefined);

    return pages.map(
      (page) =>
        new LibraryPage(
          page,
          entries.filter((entry) => entry.module === page.name)
        )
    );
  }

  isHidden(visibility: Visibility): boolean {
    return [this.entry, ...this.types].every((entry) => visibility.hiddenTypes.has(entry.name));
  }
}

export function LibraryContents({ pages, visibility }: { pages: readonly LibraryPage[]; visibility: Visibility }) {
  return (
    <nav class="contents" aria-label="Libraries">
      <ul>
        {pages.map((page) => (
          <li hidden={page.isHidden(visibility)}>
            <ContentsEntry entry={page.entry} visibility={visibility} />
            {page.types.length > 0 && (
              <ul class="declared-types">
                {page.types.map((entry) => (
                  <li hidden={visibility.hiddenTypes.has(entry.name)}>
                    <ContentsEntry entry={entry} visibility={visibility} />
                  </li>
                ))}
              </ul>
            )}
          </li>
        ))}
      </ul>
    </nav>
  );
}

function ContentsEntry({ entry, visibility }: { entry: Entry; visibility: Visibility }) {
  return (
    <>
      <LinkTo link={new Link.Type({ name: entry.name })} className="entry">
        {entry.name}
      </LinkTo>
      {entry.members.length > 0 && (
        <ul>
          {entry.members.map((name) => (
            <li hidden={visibility.hiddenMembers.get(entry.name)?.has(name) ?? false}>
              <LinkTo link={new Link.Member({ owner: entry.name, name })}>{name}</LinkTo>
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

export function LibraryPageView({
  page,
  sections,
  visibility
}: {
  page: LibraryPage;
  sections: ReadonlyMap<string, Section>;
  visibility: Visibility;
}) {
  const section = sections.get(page.entry.name);

  if (section === undefined) return null;

  return (
    <div class="library-page" hidden={page.isHidden(visibility)}>
      <SectionView
        section={section}
        isHidden={false}
        hiddenMembers={visibility.hiddenMembers.get(section.name) ?? NONE}
      />
      {page.types.map((entry) => {
        const type = sections.get(entry.name);

        return (
          type !== undefined && (
            <SectionView
              key={type.name}
              section={type}
              isHidden={visibility.hiddenTypes.has(type.name)}
              hiddenMembers={visibility.hiddenMembers.get(type.name) ?? NONE}
            />
          )
        );
      })}
    </div>
  );
}
