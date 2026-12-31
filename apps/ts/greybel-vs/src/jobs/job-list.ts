import { ProfileTable } from 'greybel-runtime';
import vscode, { CancellationError, CancellationTokenSource, type Memento } from 'vscode';
import {
  type JobControl,
  type JobDetail,
  type JobKind,
  type JobOutcome,
  type JobOutput,
  type JobProfile,
  type JobProgress,
  type JobRecord,
  JobReplacement,
  type JobRerun
} from './job';

export interface JobOptions {
  readonly kind: JobKind;
  readonly title: string;
  readonly group?: string;
  readonly notification?: boolean;
  readonly details?: readonly JobDetail[];
  readonly rerun?: JobRerun;
  readonly outputSource?: number;
  readonly describeFailure?: (error: unknown) => string;
}

export interface JobHandle extends JobControl {
  setOutput(output: JobOutput): void;
  finish(outcome: JobOutcome, message?: string): void;
}

interface ActiveJob {
  readonly record: JobRecord;
  readonly group: string | undefined;
  readonly source: CancellationTokenSource;
  readonly completion: Promise<void>;
  hasReplacement: boolean;
  end(): void;
}

export class JobList implements vscode.Disposable {
  static readonly HISTORY_LENGTH = 20;
  static readonly INTERRUPTION = 'VS Code closed during the run.';
  static readonly #STATE_KEY = 'greybel.jobs';

  readonly #state: Memento;
  readonly #activeJobs = new Map<number, ActiveJob>();
  readonly #history: JobRecord[];
  readonly #changes = new vscode.EventEmitter<void>();
  #nextId: number;

  readonly onDidChange = this.#changes.event;

  constructor(state: Memento) {
    this.#state = state;
    this.#history = state
      .get<JobRecord[]>(JobList.#STATE_KEY, [])
      .slice(0, JobList.HISTORY_LENGTH)
      .map((record) => ({ ...record, details: record.details ?? [] }));
    this.#nextId = Math.max(0, ...this.#history.map((record) => record.id)) + 1;
  }

  get records(): JobRecord[] {
    return [...[...this.#activeJobs.values()].map((job) => job.record).reverse(), ...this.#history];
  }

  async run<T>(options: JobOptions, runTask: (control: JobControl) => Promise<T>): Promise<T> {
    const job = this.#add(options);
    const control: JobControl = {
      cancellation: job.source.token,
      report: (progress) => this.#report(job, progress),
      describe: (details) => this.#describe(job, details),
      addDetail: (detail) => this.#addDetail(job, detail),
      setProfile: (profile) => this.#setProfile(job, profile)
    };

    try {
      await this.#replace(job);

      const result = options.notification
        ? await vscode.window.withProgress(
            { location: vscode.ProgressLocation.Notification, title: options.title, cancellable: true },
            (notification, cancellation) => {
              let fraction = 0;

              cancellation.onCancellationRequested(() => job.source.cancel());

              return runTask({
                cancellation: job.source.token,
                report: (progress) => {
                  const nextFraction = progress.total ? (progress.count ?? 0) / progress.total : fraction;

                  notification.report({ message: progress.text, increment: (nextFraction - fraction) * 100 });
                  fraction = nextFraction;
                  this.#report(job, progress);
                },
                describe: control.describe,
                addDetail: control.addDetail,
                setProfile: control.setProfile
              });
            }
          )
        : await runTask(control);

      this.#finish(job, 'success');

      return result;
    } catch (error) {
      if (job.hasReplacement) {
        this.#finish(job, 'replacement');

        throw new JobReplacement();
      }

      if (error instanceof CancellationError || job.source.token.isCancellationRequested) {
        this.#finish(job, 'cancellation');

        throw error instanceof CancellationError ? error : new CancellationError();
      }

      this.#finish(job, 'failure', (options.describeFailure ?? JobList.#describeError)(error));

      throw error;
    }
  }

  start(options: JobOptions): JobHandle {
    const job = this.#add(options);

    return {
      cancellation: job.source.token,
      report: (progress) => this.#report(job, progress),
      describe: (details) => this.#describe(job, details),
      addDetail: (detail) => this.#addDetail(job, detail),
      setProfile: (profile) => this.#setProfile(job, profile),
      setOutput: (output) => {
        job.record.output = output;
      },
      finish: (outcome, message) => this.#finish(job, outcome, message)
    };
  }

  cancel(id: number): void {
    this.#activeJobs.get(id)?.source.cancel();
  }

  storeOutput(sourceId: number, output: JobOutput): void {
    const record = this.records.find((candidate) => candidate.outputSource === sourceId);

    if (record === undefined) return;

    record.output = output;
    this.#save();
  }

  clearHistory(): void {
    this.#history.length = 0;
    this.#save();
    this.#changes.fire();
  }

  dispose(): void {
    for (const job of this.#activeJobs.values()) job.source.cancel();
    this.#changes.dispose();
  }

  #add(options: JobOptions): ActiveJob {
    let end = () => {};

    const completion = new Promise<void>((resolve) => (end = resolve));
    const job: ActiveJob = {
      record: {
        id: this.#nextId++,
        kind: options.kind,
        title: options.title,
        start: Date.now(),
        details: [...(options.details ?? [])],
        rerun: options.rerun,
        outputSource: options.outputSource
      },
      group: options.group,
      source: new CancellationTokenSource(),
      completion,
      hasReplacement: false,
      end
    };

    this.#activeJobs.set(job.record.id, job);
    this.#changes.fire();

    return job;
  }

  async #replace(job: ActiveJob): Promise<void> {
    if (job.group === undefined) return;

    const previousJobs = [...this.#activeJobs.values()].filter(
      (otherJob) => otherJob !== job && otherJob.group === job.group && otherJob.record.id < job.record.id
    );

    for (const otherJob of previousJobs) {
      otherJob.hasReplacement = true;
      otherJob.source.cancel();
    }

    await Promise.all(previousJobs.map((otherJob) => otherJob.completion));

    if (job.source.token.isCancellationRequested) throw new CancellationError();
  }

  #report(job: ActiveJob, progress: JobProgress): void {
    job.record.progress = progress;
    this.#changes.fire();
  }

  #describe(job: ActiveJob, details: readonly JobDetail[]): void {
    job.record.details = [...details];
    this.#changes.fire();
  }

  #addDetail(job: ActiveJob, detail: JobDetail): void {
    job.record.details = [...job.record.details.filter((item) => item.label !== detail.label), detail];
    this.#changes.fire();
  }

  #setProfile(job: ActiveJob, profile: JobProfile): void {
    const selfMicroseconds = profile.functions.reduce((total, item) => total + item.selfMicroseconds, 0);
    const summary = `${profile.functions.length} functions, ${ProfileTable.formatTime(selfMicroseconds)} self time`;

    job.record.profile = profile;
    this.#addDetail(job, { label: 'Profile', value: summary });
  }

  #finish(job: ActiveJob, outcome: JobOutcome, message?: string): void {
    if (!this.#activeJobs.delete(job.record.id)) return;

    const { progress, ...record } = job.record;

    this.#history.unshift({ ...record, end: Date.now(), outcome, message: message ?? progress?.text });
    this.#history.length = Math.min(this.#history.length, JobList.HISTORY_LENGTH);
    this.#save();
    job.source.dispose();
    job.end();
    this.#changes.fire();
  }

  #save(): void {
    const cancellationRecords = [...this.#activeJobs.values()]
      .reverse()
      .filter((job) => job.record.output !== undefined)
      .map(({ record: { progress: _progress, ...record } }): JobRecord => ({
        ...record,
        end: Date.now(),
        outcome: 'cancellation',
        message: JobList.INTERRUPTION
      }));

    void this.#state.update(JobList.#STATE_KEY, [...cancellationRecords, ...this.#history]);
  }

  static #describeError(error: unknown): string {
    return error instanceof Error ? error.message : String(error);
  }
}
