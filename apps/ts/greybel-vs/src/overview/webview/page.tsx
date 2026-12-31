import { useEffect, useState } from 'preact/hooks';

import type { OverviewChannel, OverviewState } from '../messages';
import { DaemonStatus } from './daemon-status';
import { type PaneId, PaneLayout, type PaneToggle } from './pane-layout';
import { PANES, type ProfilerSelection } from './panes';

export function OverviewPage({ channel }: { channel: OverviewChannel }) {
  const [state, setState] = useState<OverviewState | null>(null);
  const [profilerJobId, setProfilerJobId] = useState<number | null>(null);
  const [layout, setLayout] = useState(() => PaneLayout.read(channel.readState()));

  function updateLayout(update: (current: PaneLayout) => PaneLayout): void {
    setLayout((current) => {
      const next = update(current);

      if (next !== current) channel.writeState(next.createViewState());

      return next;
    });
  }

  function showProfile(id: number): void {
    setProfilerJobId(id);
    updateLayout((current) => current.expand('profiler'));
  }

  useEffect(
    () =>
      channel.listen((event) => {
        if (event.type === 'state') {
          setState(event.state);
          updateLayout((current) => current.updateHealthProblems(PaneLayout.listHealthProblems(event.state)));
        } else if (event.type === 'showProfile') showProfile(event.id);
      }),
    [channel]
  );

  useEffect(() => channel.post({ type: 'ready' }), [channel]);

  if (state === null) return <p class="empty">Loading...</p>;

  const profiler: ProfilerSelection = { id: profilerJobId, select: setProfilerJobId, show: showProfile };
  const createToggle = (pane: PaneId): PaneToggle => ({
    hasCollapsedBody: layout.isCollapsed(pane),
    onToggle: () => updateLayout((current) => current.toggle(pane))
  });

  return (
    <div class="overview">
      {state.daemon === null ? null : <DaemonStatus daemon={state.daemon} channel={channel} />}
      {PaneLayout.listPanes(state).map((pane) => {
        const Pane = PANES[pane];

        return <Pane key={pane} state={state} channel={channel} toggle={createToggle(pane)} profiler={profiler} />;
      })}
    </div>
  );
}
