import type { SetupChannel, SetupState } from '../messages';
import { Readiness, type StatusReport } from '../../doctor/greyhack-setup.generated';
import { Icon, IconButton } from '../../webview/ui/icon';
import { Pane } from '../../webview/ui/pane';
import { PathLabel } from '../../webview/ui/path-label';

export function GameCard({
  state,
  report,
  channel
}: {
  state: SetupState;
  report: StatusReport | null;
  channel: SetupChannel;
}) {
  const status = report?.status;
  const port = report === null ? null : (report.status.port ?? `${report.defaultPort} (default)`);
  const actions = (
    <>
      <IconButton icon="search" label="Search for Grey Hack again" onClick={() => channel.post({ type: 'locate' })} />
      <IconButton
        icon="folder-opened"
        label="Choose the game's folder..."
        onClick={() => channel.post({ type: 'chooseFolder' })}
      />
    </>
  );

  return (
    <Pane title="Game" actions={actions}>
      <dl class="status">
        <dt>Folder</dt>
        <dd>{status === undefined ? 'Not found' : <PathLabel path={status.folder} />}</dd>
        {status === undefined ? null : (
          <>
            <dt>BepInEx</dt>
            <dd>
              {status.bepinex === null
                ? 'Not installed'
                : `BepInEx ${status.bepinex.major}${status.bepinex.version === '' ? '' : ` (${status.bepinex.version})`}`}
            </dd>
            <dt>Message hook</dt>
            <dd>
              {status.hook === null
                ? 'Not installed'
                : `${status.hook}${status.hookVersion === null ? '' : ` ${status.hookVersion}`}`}
            </dd>
            <dt>Port</dt>
            <dd>{port}</dd>
          </>
        )}
      </dl>
      {state.locateFailure === null ? null : <p class="failure">{state.locateFailure}</p>}
      {report === null ? null : (
        <p class="readiness">
          {status?.readiness instanceof Readiness.Ready ? <Icon name="pass-filled" /> : <Icon name="warning" />}
          {report.readinessText}
        </p>
      )}
      {status?.launchOption == null ? null : (
        <>
          <p>Start the game from Steam with this launch option (Properties, Launch Options):</p>
          <div class="launch-option">
            <code>{status.launchOption}</code>
            <IconButton
              icon="copy"
              label="Copy the launch option"
              onClick={() => channel.post({ type: 'copy', text: status.launchOption ?? '' })}
            />
          </div>
        </>
      )}
    </Pane>
  );
}
