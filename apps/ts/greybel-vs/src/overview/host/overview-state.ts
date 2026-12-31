import type { WorldDescription as SavedWorldDescription } from 'greybel-runtime-client';

import type { DaemonLink } from '../../daemon/link';
import type { WorldService } from '../../daemon/world';
import type { DoctorTool } from '../../doctor/tool';
import type { GameWatchService } from '../../game/watch';
import type { JobList } from '../../jobs/job-list';
import type { PanelEvent } from '../../setup/messages';
import type { SetupHost } from '../../setup/panel';
import type { SetupTool } from '../../setup/tool';
import type { ActionCommand, OverviewState, WorldStorageEntry } from '../messages';
import type { DoctorMonitor } from './monitors/doctor-monitor';
import type { GameMonitor } from './monitors/game-monitor';
import type { ProjectMonitor } from './monitors/project-monitor';

export type NativeAccess =
  | {
      readonly daemonLink: DaemonLink;
      readonly setupTool: SetupTool;
      readonly gameWatch: GameWatchService;
      readonly doctorTool: DoctorTool;
      readonly createSetup: (post: (event: PanelEvent) => void) => SetupHost;
    }
  | { readonly unavailability: string; readonly doctorUnavailability: string; readonly canInstall: boolean };

export const ACTIONS: readonly ActionCommand[] = [
  'greybel.buildRootFile',
  'greybel.import',
  'greybel.debug.runRootFile',
  'greybel.debug.debugRootFile',
  'greybel.debug.runWithProfiling',
  'greybel.api',
  'greybel.preview',
  'greybel.share',
  'greybel.resetWorld',
  'greybel.createManifest'
];

export interface OverviewStateInput {
  readonly project: ProjectMonitor;
  readonly jobs: JobList;
  readonly game: GameMonitor | undefined;
  readonly doctor: DoctorMonitor | undefined;
  readonly world: WorldService;
  readonly worldEntries: readonly WorldStorageEntry[] | null;
  readonly access: NativeAccess;
}

export function createOverviewState({
  project,
  jobs,
  game,
  doctor,
  world,
  worldEntries,
  access
}: OverviewStateInput): OverviewState {
  return {
    project: project.state,
    jobs: jobs.records,
    daemon: 'daemonLink' in access ? access.daemonLink.state : null,
    game: game?.state ?? null,
    gameUnavailability: 'unavailability' in access ? access.unavailability : null,
    doctor: doctor?.state ?? null,
    doctorUnavailability: 'doctorUnavailability' in access ? access.doctorUnavailability : null,
    canInstallNativePrograms: 'canInstall' in access && access.canInstall,
    world: world.lastWorld ?? null,
    worldEntries,
    actions: 'setupTool' in access ? ACTIONS : ACTIONS.filter((command) => command !== 'greybel.import')
  };
}

export function createWorldEntries(worlds: readonly SavedWorldDescription[]): WorldStorageEntry[] {
  return worlds.map(({ entry, isRunning }) => ({
    seed: entry.seed,
    file: entry.file,
    size: entry.size.toString(),
    created: entry.created,
    lastUsed: entry.lastUsed,
    isReadable: entry.isReadable,
    isRunning
  }));
}
