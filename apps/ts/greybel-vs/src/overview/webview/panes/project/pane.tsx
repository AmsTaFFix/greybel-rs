import { Icon, type IconName } from '../../../../webview/ui/icon';
import { ListRow } from '../../../../webview/ui/list-row';
import { Pane } from '../../../../webview/ui/pane';
import type { ActionCommand, OverviewChannel, ProjectState } from '../../../messages';
import type { PaneProps } from '../../panes';
import { BuildEntries } from './build-entries';
import { EntrySelect } from './entry-select';
import { ProfileSelect } from './profile-select';

interface Action {
  readonly command: ActionCommand;
  readonly label: string;
  readonly icon: IconName;
}

const MAIN_ACTIONS: readonly Action[] = [
  { command: 'greybel.debug.runRootFile', label: 'Run', icon: 'play' },
  { command: 'greybel.debug.debugRootFile', label: 'Debug', icon: 'debug-alt' },
  { command: 'greybel.buildRootFile', label: 'Build', icon: 'tools' }
];

const MORE_ACTIONS: readonly Action[] = [
  { command: 'greybel.debug.runWithProfiling', label: 'Run with profiling', icon: 'graph' },
  { command: 'greybel.import', label: 'Import into Grey Hack', icon: 'cloud-upload' },
  { command: 'greybel.preview', label: 'Preview output', icon: 'open-preview' },
  { command: 'greybel.share', label: 'Share', icon: 'link-external' },
  { command: 'greybel.api', label: 'API reference', icon: 'book' }
];

function ManifestRow({ project: { manifest, failure }, channel }: { project: ProjectState; channel: OverviewChannel }) {
  if (failure !== null) {
    return (
      <ListRow
        icon="error"
        iconClass="failure"
        label="Project can't be read"
        title={failure}
        details={<div class="row-detail failure">{failure}</div>}
      />
    );
  }

  if (manifest === null) {
    return (
      <ListRow
        icon="new-file"
        label="Create greybel.json"
        onClick={() => channel.post({ type: 'run', command: 'greybel.createManifest' })}
      />
    );
  }

  return (
    <ListRow
      icon="json"
      label="greybel.json"
      description={manifest.path === 'greybel.json' ? undefined : manifest.path}
      title={manifest.path}
      onClick={() => channel.post({ type: 'openFile', uri: manifest.uri })}
    />
  );
}

function ProjectRows({ project, channel }: { project: ProjectState; channel: OverviewChannel }) {
  return (
    <ul class="rows">
      <EntrySelect project={project} channel={channel} />
      <ProfileSelect project={project} channel={channel} />
      <ManifestRow project={project} channel={channel} />
    </ul>
  );
}

export function ProjectPane({ state: { project, actions }, channel, toggle }: PaneProps) {
  const isAvailable = ({ command }: Action) => actions.includes(command);

  return (
    <Pane title="Project" {...toggle}>
      {project === null ? (
        <p class="empty">Open a GreyScript file to show its project.</p>
      ) : (
        <>
          <ProjectRows project={project} channel={channel} />
          <BuildEntries project={project} channel={channel} />
        </>
      )}
      <div class="pane-buttons main-actions">
        {MAIN_ACTIONS.filter(isAvailable).map(({ command, label, icon }, index) => (
          <button
            key={command}
            class={index === 0 ? undefined : 'secondary'}
            onClick={() => channel.post({ type: 'run', command })}
          >
            <Icon name={icon} /> {label}
          </button>
        ))}
      </div>
      <ul class="rows">
        {MORE_ACTIONS.filter(isAvailable).map(({ command, label, icon }) => (
          <ListRow key={command} icon={icon} label={label} onClick={() => channel.post({ type: 'run', command })} />
        ))}
        {project === null || project.manifest === null ? null : (
          <ListRow
            icon="rocket"
            label="Create launch configurations"
            title="Adds a launch configuration for each greybel.json entry to launch.json"
            onClick={() => channel.post({ type: 'createLaunchConfigurations' })}
          />
        )}
        <ListRow
          icon="settings-gear"
          label="Settings"
          title="Greybel's settings"
          onClick={() => channel.post({ type: 'openSettings' })}
        />
      </ul>
    </Pane>
  );
}
