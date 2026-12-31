import { ListRow } from '../../../../webview/ui/list-row';
import { SelectRow } from '../../../../webview/ui/select-row';
import type { OverviewChannel, ProjectState } from '../../../messages';

const NO_PROFILE = '';

export function ProfileSelect({
  project: { profile, profiles },
  channel
}: {
  project: ProjectState;
  channel: OverviewChannel;
}) {
  if (profiles.length === 0) {
    return <ListRow icon="versions" label="Profile" description="No profiles" title="greybel.json has no profiles." />;
  }

  const names = profile === null || profiles.includes(profile) ? profiles : [...profiles, profile];

  return (
    <SelectRow
      icon="versions"
      label="Profile"
      value={profile ?? NO_PROFILE}
      options={[{ value: NO_PROFILE, label: 'No profile' }, ...names.map((name) => ({ value: name, label: name }))]}
      title="The greybel.json profile used by builds and runs"
      onSelect={(value) => channel.post({ type: 'selectProfile', profile: value === NO_PROFILE ? null : value })}
    />
  );
}
