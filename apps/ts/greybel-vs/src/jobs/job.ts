import { type DeployProgress, DeployStage } from 'greybel-builder';
import type { TerminalLineLimits } from 'greybel-project';
import { CancellationError, type CancellationToken, type DebugConfiguration } from 'vscode';

export type JobKind = 'build' | 'import' | 'run' | 'debug';

export type JobOutcome = 'success' | 'failure' | 'cancellation' | 'replacement';

export class JobProgress {
  private static readonly STAGE_LABELS: Partial<Record<DeployStage, string>> = {
    [DeployStage.Upload]: 'Sending files to the message hook',
    [DeployStage.Allocation]: 'Starting the deploy script in Grey Hack',
    [DeployStage.PreScript]: 'Creating the folders in Grey Hack',
    [DeployStage.FileCreation]: 'Creating files in Grey Hack',
    [DeployStage.PostScript]: 'Compiling in Grey Hack',
    [DeployStage.Cleanup]: 'Closing CodeEditor and Terminal in Grey Hack',
    [DeployStage.Write]: 'Writing files in Grey Hack'
  };

  constructor(
    readonly text: string,
    readonly count?: number,
    readonly total?: number
  ) {}

  /** Matches greybel-builder's `DeployProgress` display. */
  static createFromDeploy(progress: DeployProgress): JobProgress {
    const path = progress.path ?? '';

    switch (progress.stage) {
      case DeployStage.Check:
        return new JobProgress(
          `Checked the assets in Grey Hack: ${progress.count} of ${progress.total} unchanged`,
          progress.count,
          progress.total
        );
      case DeployStage.Deletion:
        return new JobProgress(`Deleted ${path} in Grey Hack`);
      case DeployStage.CompilationStart:
        return new JobProgress(`Compiling ${path} in Grey Hack`);
      case DeployStage.CompilationEnd:
        return new JobProgress(`Compiled ${path} in Grey Hack`);
      case DeployStage.Failure:
        return new JobProgress(`The deploy script's ${path} failed in Grey Hack: ${progress.message ?? ''}`);
      case DeployStage.Completion: {
        const report = progress.report;

        return new JobProgress(
          report === undefined
            ? 'Deployed into Grey Hack'
            : `Deployed into Grey Hack: ${report.writeCount} written, ${report.matchCount} unchanged, ${report.deleteCount} deleted, ${report.compileCount} compiled`
        );
      }
    }

    const count = progress.total > 0 ? `: ${progress.count} of ${progress.total}` : '';
    const file = path !== '' ? ` (${path})` : '';
    const text = `${JobProgress.STAGE_LABELS[progress.stage] ?? ''}${count}${file}`;

    return progress.total > 0 ? new JobProgress(text, progress.count, progress.total) : new JobProgress(text);
  }
}

export interface JobDetail {
  readonly label: string;
  readonly value: string;
}

export interface ProfileSourceLocation {
  readonly uri: string;
  readonly line: number;
  readonly character: number;
}

export interface JobFunctionProfile {
  readonly name: string;
  readonly location?: ProfileSourceLocation;
  readonly calls: number;
  readonly totalMicroseconds: number;
  readonly selfMicroseconds: number;
  readonly waitMicroseconds: number;
}

export interface JobProfile {
  readonly functions: readonly JobFunctionProfile[];
}

export interface DebugRerun {
  readonly kind: 'debug';
  readonly folder?: string;
  readonly configuration: DebugConfiguration & { readonly noDebug?: boolean };
}

export interface BuildRerun {
  readonly kind: 'build';
  readonly entries: readonly string[];
  readonly profile?: string;
}

export type JobRerun = DebugRerun | BuildRerun;

export interface JobOutput {
  readonly label: string;
  readonly lineLimits?: TerminalLineLimits;
  /** Undefined while the run follows the preview's terminal size. */
  readonly terminalSize?: { readonly width: number; readonly height: number };
  /** Binary-encoded greybel-terminal-text `ReadScreen` output preceding `data`. */
  readonly state?: number[];
  /** Binary-encoded `Output` values after `state`, capped by the preview. */
  readonly data: number[];
}

export interface JobRecord {
  readonly id: number;
  readonly kind: JobKind;
  readonly title: string;
  readonly start: number;
  end?: number;
  outcome?: JobOutcome;
  message?: string;
  progress?: JobProgress;
  details: JobDetail[];
  rerun?: JobRerun;
  profile?: JobProfile;
  outputSource?: number;
  output?: JobOutput;
}

export interface JobControl {
  readonly cancellation: CancellationToken;
  report(progress: JobProgress): void;
  describe(details: readonly JobDetail[]): void;
  addDetail(detail: JobDetail): void;
  setProfile(profile: JobProfile): void;
}

export class JobReplacement extends CancellationError {}
