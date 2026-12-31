import type { FunctionComponent } from 'preact';

import type { OverviewChannel, OverviewState } from '../messages';
import type { PaneId, PaneToggle } from './pane-layout';
import { GamePane } from './panes/game/pane';
import { HealthPane } from './panes/health/pane';
import { JobsPane } from './panes/jobs/pane';
import { ProfilerPane } from './panes/profiler/pane';
import { ProjectPane } from './panes/project/pane';
import { SimulatorPane } from './panes/simulator/pane';

export interface ProfilerSelection {
  readonly id: number | null;
  readonly select: (id: number) => void;
  readonly show: (id: number) => void;
}

export interface PaneProps {
  readonly state: OverviewState;
  readonly channel: OverviewChannel;
  readonly toggle: PaneToggle;
  readonly profiler: ProfilerSelection;
}

export type PaneComponent = FunctionComponent<PaneProps>;

export const PANES: Readonly<Record<PaneId, PaneComponent>> = {
  project: ProjectPane,
  jobs: JobsPane,
  profiler: ProfilerPane,
  game: GamePane,
  simulator: SimulatorPane,
  health: HealthPane
};
