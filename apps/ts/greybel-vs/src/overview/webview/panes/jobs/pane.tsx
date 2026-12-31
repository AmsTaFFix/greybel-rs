import { Fragment } from 'preact';
import { useState } from 'preact/hooks';

import type { JobKind, JobOutcome, JobRecord } from '../../../../jobs/job';
import { IconButton, type IconName } from '../../../../webview/ui/icon';
import { ListRow } from '../../../../webview/ui/list-row';
import { Pane } from '../../../../webview/ui/pane';
import type { OverviewChannel } from '../../../messages';
import type { PaneProps } from '../../panes';
import { formatDuration, formatTime } from './job-time';

const RERUN_LABELS: Record<JobKind, string> = {
  build: 'Build again',
  import: 'Run again',
  run: 'Run again',
  debug: 'Debug again'
};

const OUTCOMES: Record<JobOutcome, { readonly icon: IconName; readonly text: string; readonly className: string }> = {
  success: { icon: 'pass', text: 'Done', className: 'success' },
  failure: { icon: 'error', text: 'Failed', className: 'failure' },
  cancellation: { icon: 'circle-slash', text: 'Stopped', className: 'muted' },
  replacement: { icon: 'debug-restart', text: 'Replaced by a newer job', className: 'muted' }
};

function ActiveJob({ job, channel }: { job: JobRecord; channel: OverviewChannel }) {
  const { progress } = job;
  const fraction = progress?.total ? (progress.count ?? 0) / progress.total : undefined;

  return (
    <ListRow
      icon="loading"
      hasSpinAnimation
      label={job.title}
      title={progress === undefined ? job.title : `${job.title}\n${progress.text}`}
      actions={
        <IconButton icon="debug-stop" label="Cancel" onClick={() => channel.post({ type: 'cancelJob', id: job.id })} />
      }
      details={
        <>
          {progress === undefined ? null : <div class="row-detail">{progress.text}</div>}
          <div class="row-progress" role="progressbar" aria-label={progress?.text ?? job.title}>
            {fraction === undefined ? (
              <span class="indeterminate" />
            ) : (
              <span style={{ width: `${Math.round(fraction * 100)}%` }} />
            )}
          </div>
        </>
      }
    />
  );
}

function JobHistoryEntry({
  job,
  channel,
  onShowProfile
}: {
  job: JobRecord;
  channel: OverviewChannel;
  onShowProfile: (id: number) => void;
}) {
  const [isExpanded, setExpansion] = useState(false);
  const outcome = OUTCOMES[job.outcome ?? 'success'];
  const duration = job.end === undefined ? '' : ` · ${formatDuration(job.end - job.start)}`;
  const hasFailure = job.outcome === 'failure' && Boolean(job.message);
  const hasDetails = hasFailure || job.details.length > 0;
  const rerunLabel = RERUN_LABELS[job.kind];
  const outputSource = job.outputSource;

  return (
    <ListRow
      icon={outcome.icon}
      iconClass={outcome.className}
      label={job.title}
      description={`${formatTime(job.start)}${duration}`}
      title={`${job.title}\n${outcome.text}${job.message ? `: ${job.message}` : ''}`}
      onClick={hasDetails ? () => setExpansion(!isExpanded) : undefined}
      isExpanded={hasDetails ? isExpanded : undefined}
      actions={
        <>
          {outputSource === undefined ? null : (
            <IconButton
              icon="open-preview"
              label="Open output"
              onClick={() => channel.post({ type: 'openOutput', sourceId: outputSource })}
            />
          )}
          {job.profile === undefined ? null : (
            <IconButton icon="graph" label="Show profile" onClick={() => onShowProfile(job.id)} />
          )}
          {job.rerun === undefined ? null : (
            <IconButton
              icon="debug-restart"
              label={rerunLabel}
              onClick={() => channel.post({ type: 'rerunJob', id: job.id })}
            />
          )}
        </>
      }
      details={
        <>
          {hasFailure ? <div class="row-detail failure">{job.message}</div> : null}
          {job.details.length === 0 ? null : (
            <dl class="status job-details">
              {job.details.map((detail) => (
                <Fragment key={detail.label}>
                  <dt>{detail.label}</dt>
                  <dd>{detail.value}</dd>
                </Fragment>
              ))}
            </dl>
          )}
        </>
      }
    />
  );
}

export function JobsPane({ state: { jobs }, channel, toggle, profiler }: PaneProps) {
  const activeJobs = jobs.filter((job) => job.outcome === undefined);
  const pastJobs = jobs.filter((job) => job.outcome !== undefined);

  return (
    <Pane
      title="Jobs"
      {...toggle}
      actions={
        <IconButton
          icon="clear-all"
          label="Clear job history"
          isInactive={pastJobs.length === 0}
          onClick={() => channel.post({ type: 'clearHistory' })}
        />
      }
    >
      {jobs.length === 0 ? (
        <p class="empty">Builds, imports, runs and debug sessions appear here.</p>
      ) : (
        <ul class="rows">
          {activeJobs.map((job) => (
            <ActiveJob key={job.id} job={job} channel={channel} />
          ))}
          {pastJobs.map((job) => (
            <JobHistoryEntry key={job.id} job={job} channel={channel} onShowProfile={profiler.show} />
          ))}
        </ul>
      )}
    </Pane>
  );
}
