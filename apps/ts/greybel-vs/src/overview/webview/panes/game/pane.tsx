import { useMemo } from 'preact/hooks';

import { StatusReportText } from '../../../../setup/report-text';
import { Readiness } from '../../../../doctor/greyhack-setup.generated';
import { IconButton } from '../../../../webview/ui/icon';
import { ListRow } from '../../../../webview/ui/list-row';
import { Pane } from '../../../../webview/ui/pane';
import type { GameSession, GameState } from '../../../messages';
import { DaemonRequirementRow } from '../../daemon-status';
import type { PaneProps } from '../../panes';

function SessionRow({ game }: { game: GameState }) {
  const { session } = game;

  if (session === null) {
    return (
      <ListRow
        icon="debug-disconnect"
        iconClass="muted"
        label="Game not running"
        description={`port ${game.port}`}
        title={game.sessionFailure ?? `The message hook doesn't respond on port ${game.port}.`}
      />
    );
  }

  return <ActiveSessionRow session={session} port={game.port} />;
}

function ActiveSessionRow({ session, port }: { session: GameSession; port: number }) {
  const kind = session.isSinglePlayer ? 'Single-player' : 'Multiplayer';
  const isCurrent = session.hookVersion === session.targetHookVersion;

  return (
    <>
      <ListRow
        icon={session.hasPlayer ? 'pass-filled' : 'warning'}
        iconClass={session.hasPlayer ? 'success' : 'warning'}
        label={session.hasPlayer ? `${kind} session` : 'No session loaded'}
        description={`Grey Hack ${session.gameVersion}`}
      />
      <ListRow
        icon={isCurrent ? 'plug' : 'warning'}
        iconClass={isCurrent ? undefined : 'warning'}
        label={`Message hook ${session.hookVersion}`}
        description={`port ${port}`}
        title={isCurrent ? undefined : `This Greybel uses message hook ${session.targetHookVersion}.`}
        details={
          isCurrent ? null : (
            <div class="row-detail warning">This Greybel uses message hook {session.targetHookVersion}.</div>
          )
        }
      />
    </>
  );
}

function InstallRows({ game }: { game: GameState }) {
  const installReport = useMemo(
    () => (game.installText === null ? null : StatusReportText.read(game.installText)),
    [game.installText]
  );

  if (installReport === null) {
    return (
      <ListRow
        icon={game.installFailure === null ? 'search' : 'error'}
        iconClass={game.installFailure === null ? 'muted' : 'failure'}
        label={game.installFailure === null ? 'Searching for Grey Hack...' : "Grey Hack wasn't found"}
        title={game.installFailure ?? undefined}
      />
    );
  }

  const { status } = installReport;
  const isReady = status.readiness instanceof Readiness.Ready;

  return (
    <>
      <ListRow
        icon={isReady ? 'pass-filled' : 'warning'}
        iconClass={isReady ? 'success' : 'warning'}
        label={isReady ? 'Installed' : 'Setup incomplete'}
        description={status.folder}
        title={`${installReport.readinessText}\n${status.folder}`}
        details={isReady ? null : <div class="row-detail">{installReport.readinessText}</div>}
      />
      <ListRow
        icon="package"
        label="BepInEx"
        description={status.bepinex === null ? 'not installed' : `${status.bepinex.major} (${status.bepinex.version})`}
      />
      <ListRow
        icon="extensions"
        label="Message hook plugin"
        description={
          status.hook === null
            ? 'not installed'
            : `${status.hookVersion ?? status.hook}${status.port === null ? '' : ` · port ${status.port}`}`
        }
      />
    </>
  );
}

export function GamePane({ state: { daemon, game, gameUnavailability: unavailability }, channel, toggle }: PaneProps) {
  if (game === null) {
    return (
      <Pane title="Grey Hack" {...toggle}>
        <p class="empty">{unavailability ?? 'Grey Hack is out of reach here.'}</p>
      </Pane>
    );
  }

  return (
    <Pane
      title="Grey Hack"
      {...toggle}
      actions={
        <IconButton
          icon="refresh"
          label="Refresh"
          isInactive={game.isCheckActive}
          hasSpinAnimation={game.isCheckActive}
          onClick={() => channel.post({ type: 'refresh' })}
        />
      }
    >
      <ul class="rows">
        {daemon?.kind === 'failed' ? (
          <DaemonRequirementRow />
        ) : (
          <>
            <SessionRow game={game} />
            <InstallRows game={game} />
          </>
        )}
      </ul>
      <div class="pane-buttons">
        <button class="wide" onClick={() => channel.post({ type: 'openSetup' })}>
          Set Up or Update Grey Hack...
        </button>
      </div>
    </Pane>
  );
}
