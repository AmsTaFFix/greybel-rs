import { DoctorClient } from '../doctor/client';
import { ChangeGame, DescribeGame, type GameChange } from '../doctor/doctor.client.generated';
import type { StatusReport } from '../doctor/greyhack-setup.generated';

export class SetupTool {
  readonly #client: DoctorClient;

  constructor(client: DoctorClient) {
    this.#client = client;
  }

  readStatus(folder?: string): Promise<StatusReport> {
    return this.#client.send((doctor) =>
      doctor.send(new DescribeGame({ game: DoctorClient.resolveGameFolder(folder) }))
    );
  }

  change(
    change: GameChange,
    folder: string | undefined,
    reportProgress: (message: string) => void
  ): Promise<StatusReport> {
    return this.#client.send(
      (doctor) => doctor.send(new ChangeGame({ game: DoctorClient.resolveGameFolder(folder), change })),
      reportProgress
    );
  }
}
