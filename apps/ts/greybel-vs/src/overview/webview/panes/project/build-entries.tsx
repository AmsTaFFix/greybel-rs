import { CheckRow } from '../../../../webview/ui/check-row';
import type { OverviewChannel, ProjectState } from '../../../messages';

/** At least one build entry must remain selected. */
export function BuildEntries({
  project: { entries, buildEntries },
  channel
}: {
  project: ProjectState;
  channel: OverviewChannel;
}) {
  if (entries.length < 2) return null;

  const select = (uri: string, isChecked: boolean) => {
    const uris = entries
      .map((entry) => entry.uri)
      .filter((entry) => (entry === uri ? isChecked : buildEntries.includes(entry)));

    channel.post({ type: 'selectBuildEntries', uris });
  };

  return (
    <>
      <h3 class="row-group">Entries to build</h3>
      <ul class="rows" aria-label="Entries to build">
        {entries.map(({ uri, path }) => {
          const isChecked = buildEntries.includes(uri);

          return (
            <CheckRow
              key={uri}
              label={path}
              title={path}
              isChecked={isChecked}
              isInactive={isChecked && buildEntries.length === 1}
              onChange={(value) => select(uri, value)}
            />
          );
        })}
      </ul>
    </>
  );
}
