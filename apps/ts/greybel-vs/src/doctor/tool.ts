import { type DoctorReport, Fix } from './doctor.generated';
import { Configuration } from '../settings/configuration';
import { DoctorClient } from './client';
import type { DaemonUpdate } from './daemon-update';
import { ApplyFix, Check } from './doctor.client.generated';

export class DoctorTool {
  readonly #client: DoctorClient;
  readonly #daemonUpdate: DaemonUpdate;
  readonly #toolchainFolder: string;

  constructor(client: DoctorClient, daemonUpdate: DaemonUpdate, toolchainFolder: string) {
    this.#client = client;
    this.#daemonUpdate = daemonUpdate;
    this.#toolchainFolder = toolchainFolder;
  }

  readReport(): Promise<DoctorReport> {
    return this.#client.send((doctor) => doctor.send(new Check(this.#createContext())));
  }

  /** Updates the daemon directly because its doctor task cannot replace itself. */
  async applyFix(fix: Fix, reportProgress: (message: string) => void): Promise<DoctorReport> {
    if (fix instanceof Fix.UpdateDaemon) {
      await this.#daemonUpdate.run(fix.version, reportProgress);

      return this.readReport();
    }

    return this.#client.send((doctor) => doctor.send(new ApplyFix({ fix, ...this.#createContext() })), reportProgress);
  }

  #createContext(): Check.Fields {
    return {
      daemonPort: new Configuration().getSettings().daemon.port,
      game: DoctorClient.resolveGameFolder(),
      toolchainFolder: this.#toolchainFolder
    };
  }
}
