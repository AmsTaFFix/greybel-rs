import type { DaemonLinkState } from '../../daemon/link';
import { ListRow } from '../../webview/ui/list-row';
import type { OverviewChannel } from '../messages';

function DaemonRow({ daemon, channel }: { daemon: DaemonLinkState; channel: OverviewChannel }) {
  switch (daemon.kind) {
    case 'starting':
      return <ListRow icon="loading" iconClass="muted" hasSpinAnimation label="Starting the daemon..." />;
    case 'running':
      return (
        <ListRow icon="pass-filled" iconClass="success" label="Daemon running" description={`port ${daemon.port}`} />
      );
    case 'failed':
      return (
        <ListRow
          icon="error"
          iconClass="failure"
          label="Daemon not running"
          title={daemon.reason}
          details={
            <div class="row-detail">
              {daemon.reason}
              <div class="row-buttons">
                <button onClick={() => channel.post({ type: 'retryDaemon' })}>Retry</button>
              </div>
            </div>
          }
        />
      );
  }
}

export function DaemonStatus({ daemon, channel }: { daemon: DaemonLinkState; channel: OverviewChannel }) {
  return (
    <ul class="rows daemon-status" aria-label="Daemon">
      <DaemonRow daemon={daemon} channel={channel} />
    </ul>
  );
}

export function DaemonRequirementRow() {
  return <ListRow icon="debug-disconnect" iconClass="muted" label="Needs the daemon" description="see above" />;
}
