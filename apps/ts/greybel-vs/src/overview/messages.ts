import type { JobRecord, ProfileSourceLocation } from '../jobs/job';
import type { WorldListEntry } from 'greybel-runtime-client';

import type { DaemonLinkState } from '../daemon/link';
import type { WorldDescription } from '../daemon/world';
import type { WebviewChannel } from '../webview/channel';

/** `size` is a string as `postMessage` can't send a `bigint`. */
export type WorldStorageEntry = Omit<WorldListEntry.Fields, 'size'> & {
  readonly size: string;
  readonly isRunning: boolean;
};

export interface GameSession {
  readonly hookVersion: string;
  readonly targetHookVersion: string;
  readonly gameVersion: string;
  readonly hasPlayer: boolean;
  readonly isSinglePlayer: boolean;
}

export interface GameState {
  readonly installText: string | null;
  readonly installFailure: string | null;
  readonly session: GameSession | null;
  readonly sessionFailure: string | null;
  readonly port: number;
  readonly isCheckActive: boolean;
}

export interface DoctorCheck {
  readonly id: string;
  readonly area: string;
  /** From the schema documentation of the check id. */
  readonly description: string | null;
  /** From the schema documentation of the area. */
  readonly areaDescription: string | null;
  readonly state: string;
  readonly title: string;
  readonly detail: string;
  readonly fix: string | null;
  readonly manual: string | null;
}

export interface DoctorState {
  readonly checks: readonly DoctorCheck[] | null;
  readonly failure: string | null;
  readonly activeFix: string | null;
  readonly progress: string | null;
  readonly isCheckActive: boolean;
}

export type ActionCommand =
  | 'greybel.buildRootFile'
  | 'greybel.import'
  | 'greybel.debug.runRootFile'
  | 'greybel.debug.debugRootFile'
  | 'greybel.debug.runWithProfiling'
  | 'greybel.api'
  | 'greybel.preview'
  | 'greybel.share'
  | 'greybel.resetWorld'
  | 'greybel.createManifest';

export interface ProjectFile {
  readonly path: string;
  readonly uri: string;
}

export interface ProjectState {
  readonly entry: ProjectFile;
  readonly entries: readonly ProjectFile[];
  readonly buildEntries: readonly string[];
  readonly profile: string | null;
  readonly profiles: readonly string[];
  readonly manifest: ProjectFile | null;
  readonly failure: string | null;
}

export interface OverviewState {
  readonly project: ProjectState | null;
  readonly daemon: DaemonLinkState | null;
  readonly jobs: readonly JobRecord[];
  readonly game: GameState | null;
  readonly gameUnavailability: string | null;
  readonly doctor: DoctorState | null;
  readonly doctorUnavailability: string | null;
  readonly canInstallNativePrograms: boolean;
  readonly world: WorldDescription | null;
  readonly worldEntries: readonly WorldStorageEntry[] | null;
  readonly actions: readonly ActionCommand[];
}

export type OverviewRequest =
  | { readonly type: 'ready' }
  | { readonly type: 'refresh' }
  | { readonly type: 'retryDaemon' }
  | { readonly type: 'cancelJob'; readonly id: number }
  | { readonly type: 'clearHistory' }
  | { readonly type: 'rerunJob'; readonly id: number }
  | { readonly type: 'openSource'; readonly location: ProfileSourceLocation }
  | { readonly type: 'openOutput'; readonly sourceId: number }
  | { readonly type: 'openFile'; readonly uri: string }
  | { readonly type: 'deleteWorld'; readonly seed: string; readonly isRunning: boolean }
  | { readonly type: 'run'; readonly command: ActionCommand }
  | { readonly type: 'selectEntry'; readonly uri: string }
  | { readonly type: 'selectBuildEntries'; readonly uris: readonly string[] }
  | { readonly type: 'selectProfile'; readonly profile: string | null }
  | { readonly type: 'checkHealth' }
  | { readonly type: 'applyFix'; readonly fix: string }
  | { readonly type: 'installNativePrograms' }
  | { readonly type: 'openSetup' }
  | { readonly type: 'openSettings' }
  | { readonly type: 'createLaunchConfigurations' };

export type OverviewEvent =
  { readonly type: 'state'; readonly state: OverviewState } | { readonly type: 'showProfile'; readonly id: number };

export type OverviewChannel = WebviewChannel<OverviewRequest, OverviewEvent>;
