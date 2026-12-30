import { type DaemonUpdater, UpdateRefusal, UpdateResult } from 'greybel-daemon-client';

export class FakeUpdater implements DaemonUpdater {
  static readonly PORT = 41_999;
  static readonly RESULT = new UpdateResult({ version: '1.0.4', pid: 2, isReplacement: true });
  static readonly BUSY = UpdateRefusal.createFromCommand(
    `The Greybel daemon on port ${FakeUpdater.PORT} requires an update but has running tasks: 2 (greybel run), 3 (Build (main.src)). ` +
      'Wait for them to end, or run `greybel daemon update --force`, which stops them.',
    FakeUpdater.PORT
  );

  static readonly ABSENT_RELEASE = UpdateRefusal.createFromCommand(
    `The Greybel daemon on port ${FakeUpdater.PORT} couldn't be updated: HTTP 404`,
    FakeUpdater.PORT
  );

  readonly calls: Array<[string | undefined, string | undefined, boolean]> = [];
  readonly #refusal: UpdateRefusal | undefined;
  isClosed = false;

  constructor(refusal?: UpdateRefusal) {
    this.#refusal = refusal;
  }

  update(version: string | undefined, requirement: string | undefined, force: boolean): Promise<UpdateResult> {
    this.calls.push([version, requirement, force]);

    return this.#refusal === undefined || force ? Promise.resolve(FakeUpdater.RESULT) : Promise.reject(this.#refusal);
  }

  close(): void {
    this.isClosed = true;
  }
}
