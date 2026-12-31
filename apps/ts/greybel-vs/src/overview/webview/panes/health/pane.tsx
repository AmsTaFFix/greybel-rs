import { Fragment } from 'preact';

import { IconButton, type IconName } from '../../../../webview/ui/icon';
import { ListRow } from '../../../../webview/ui/list-row';
import { Pane } from '../../../../webview/ui/pane';
import type { DoctorCheck, DoctorState, OverviewChannel } from '../../../messages';
import { DaemonRequirementRow } from '../../daemon-status';
import type { PaneProps } from '../../panes';
import { groupChecks } from './check-group';
import { createCheckTooltip } from './check-tooltip';

const STATES: Readonly<Record<string, { readonly icon: IconName; readonly iconClass: string }>> = {
  ok: { icon: 'pass-filled', iconClass: 'success' },
  warning: { icon: 'warning', iconClass: 'warning' },
  problem: { icon: 'error', iconClass: 'failure' },
  unknown: { icon: 'question', iconClass: 'muted' }
};

const AREAS: Readonly<Record<string, string>> = {
  programs: 'Programs',
  toolchains: 'Toolchains',
  'data-folder': 'Data folder',
  daemon: 'Daemon',
  game: 'Grey Hack',
  hook: 'Message hook'
};

function CheckRow({
  check,
  activeFix,
  channel
}: {
  check: DoctorCheck;
  activeFix: string | null;
  channel: OverviewChannel;
}) {
  const { icon, iconClass } = STATES[check.state] ?? { icon: 'circle-outline', iconClass: 'muted' };
  const fix = check.fix;
  const hasInlineDetail = check.state !== 'ok' || fix !== null;

  return (
    <ListRow
      icon={icon}
      iconClass={iconClass}
      label={check.title}
      title={createCheckTooltip(check)}
      details={
        hasInlineDetail ? (
          <div class="row-detail">
            {check.detail}
            {check.manual === null ? null : <div class="muted">{check.manual}</div>}
            {fix === null ? null : (
              <div class="row-buttons">
                <button
                  disabled={activeFix !== null}
                  title={fix}
                  onClick={() => channel.post({ type: 'applyFix', fix })}
                >
                  {activeFix === fix ? 'Fixing...' : 'Fix'}
                </button>
              </div>
            )}
          </div>
        ) : null
      }
    />
  );
}

export function HealthPane({
  state: { daemon, doctor, doctorUnavailability: unavailability, canInstallNativePrograms: canInstall },
  channel,
  toggle
}: PaneProps) {
  if (doctor === null) {
    return (
      <Pane title="Health" {...toggle}>
        <p class="empty">{unavailability ?? "Greybel's checks are unavailable here."}</p>
        {canInstall ? (
          <div class="pane-buttons">
            <button class="wide" onClick={() => channel.post({ type: 'installNativePrograms' })}>
              Install Greybel's Programs...
            </button>
          </div>
        ) : null}
      </Pane>
    );
  }

  return (
    <Pane
      title="Health"
      {...toggle}
      actions={
        <IconButton
          icon="refresh"
          label="Check again"
          isInactive={doctor.isCheckActive || doctor.activeFix !== null}
          hasSpinAnimation={doctor.isCheckActive}
          onClick={() => channel.post({ type: 'checkHealth' })}
        />
      }
    >
      {daemon?.kind === 'failed' ? (
        <ul class="rows">
          <DaemonRequirementRow />
        </ul>
      ) : (
        <DoctorRows doctor={doctor} channel={channel} />
      )}
    </Pane>
  );
}

function DoctorRows({ doctor, channel }: { doctor: DoctorState; channel: OverviewChannel }) {
  const checks = doctor.checks ?? [];

  return (
    <>
      {doctor.checks === null && doctor.failure === null ? (
        <ul class="rows">
          <ListRow icon="search" iconClass="muted" label="Checking Greybel..." />
        </ul>
      ) : null}
      {groupChecks(checks).map((group) => (
        <Fragment key={group.area}>
          <h3 class="row-group" title={group.description ?? undefined}>
            {AREAS[group.area] ?? group.area}
          </h3>
          <ul class="rows" aria-label={AREAS[group.area] ?? group.area}>
            {group.checks.map((check) => (
              <CheckRow key={check.id} check={check} activeFix={doctor.activeFix} channel={channel} />
            ))}
          </ul>
        </Fragment>
      ))}
      {doctor.progress === null ? null : <div class="row-detail">{doctor.progress}</div>}
      {doctor.failure === null ? null : <div class="row-detail failure">{doctor.failure}</div>}
    </>
  );
}
