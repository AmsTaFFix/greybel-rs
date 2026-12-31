import type { WorldDescription } from '../../../../daemon/world';
import { IconButton, type IconName } from '../../../../webview/ui/icon';
import { ListRow } from '../../../../webview/ui/list-row';
import { Pane } from '../../../../webview/ui/pane';
import { DaemonRequirementRow } from '../../daemon-status';
import type { PaneProps } from '../../panes';
import { WorldSize } from './world-size';

const WORLD_KINDS: Record<WorldDescription['kind'], { readonly label: string; readonly icon: IconName }> = {
  shared: { label: 'Daemon world server', icon: 'server-environment' },
  memory: { label: 'In-memory world', icon: 'circuit-board' }
};

export function SimulatorPane({ state: { daemon, world, worldEntries }, channel, toggle }: PaneProps) {
  return (
    <Pane
      title="Simulator"
      {...toggle}
      actions={
        <IconButton
          icon="discard"
          label="Reset the simulated world"
          onClick={() => channel.post({ type: 'run', command: 'greybel.resetWorld' })}
        />
      }
    >
      {world === null ? (
        <p class="empty">A program run in the mock environment starts or joins a world.</p>
      ) : (
        <ul class="rows">
          <ListRow
            icon={WORLD_KINDS[world.kind].icon}
            label={WORLD_KINDS[world.kind].label}
            description={world.kind === 'shared' ? `port ${world.port} · saved` : "this window's, not saved"}
          />
          <ListRow icon="symbol-key" label="Seed" description={world.seed} />
        </ul>
      )}
      {daemon?.kind === 'failed' ? (
        <>
          <h3 class="row-group">Saved worlds</h3>
          <ul class="rows" aria-label="Saved worlds">
            <DaemonRequirementRow />
          </ul>
        </>
      ) : null}
      {worldEntries === null || daemon?.kind === 'failed' ? null : (
        <>
          <h3 class="row-group">Saved worlds</h3>
          {worldEntries.length === 0 ? (
            <p class="empty">No saved worlds.</p>
          ) : (
            <ul class="rows" aria-label="Saved worlds">
              {worldEntries.map((entry) => (
                <ListRow
                  key={entry.seed}
                  icon="database"
                  label={entry.seed}
                  description={`${entry.isRunning ? 'running · ' : ''}${new WorldSize(entry.size).format()} · last used ${new Date(entry.lastUsed * 1000).toLocaleString()}${entry.isReadable ? '' : ' · incompatible format'}`}
                  actions={
                    <IconButton
                      icon="trash"
                      label={`Delete saved world ${entry.seed}`}
                      onClick={() =>
                        channel.post({ type: 'deleteWorld', seed: entry.seed, isRunning: entry.isRunning })
                      }
                    />
                  }
                />
              ))}
            </ul>
          )}
        </>
      )}
    </Pane>
  );
}
