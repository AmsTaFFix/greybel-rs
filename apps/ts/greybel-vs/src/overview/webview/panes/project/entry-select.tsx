import { IconButton } from '../../../../webview/ui/icon';
import { ListRow } from '../../../../webview/ui/list-row';
import { SelectRow } from '../../../../webview/ui/select-row';
import type { OverviewChannel, ProjectState } from '../../../messages';

export function EntrySelect({
  project: { entry, entries },
  channel
}: {
  project: ProjectState;
  channel: OverviewChannel;
}) {
  const openEntry = () => channel.post({ type: 'openFile', uri: entry.uri });

  if (entries.length < 2) {
    return <ListRow icon="file-code" label="Entry" description={entry.path} title={entry.path} onClick={openEntry} />;
  }

  return (
    <SelectRow
      icon="file-code"
      label="Entry"
      value={entry.uri}
      options={entries.map(({ uri, path }) => ({ value: uri, label: path }))}
      title="The entry that Run, Debug, Run with profiling and Import use"
      actions={<IconButton icon="go-to-file" label="Open the entry" onClick={openEntry} />}
      onSelect={(uri) => channel.post({ type: 'selectEntry', uri })}
    />
  );
}
