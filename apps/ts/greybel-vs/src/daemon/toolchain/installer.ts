import { spawn } from 'child_process';
import { createHash } from 'crypto';
import { chmod, mkdir, rm, writeFile } from 'fs/promises';
import { createInterface } from 'readline';
import { ProgramBlock, type ToolchainStore } from 'greybel-daemon-client';

import { ReleaseFeed } from './release-feed';

export class DaemonInstaller {
  readonly #store: ToolchainStore;
  readonly #feed: ReleaseFeed;

  constructor(store: ToolchainStore, feed: ReleaseFeed) {
    this.#store = store;
    this.#feed = feed;
  }

  async install(reportProgress: (message: string) => void): Promise<void> {
    reportProgress('Downloading greybel-daemon');

    const program = await this.#download();

    try {
      await this.#run(program, reportProgress);
    } finally {
      await rm(program, { force: true });
    }
  }

  async #download(): Promise<string> {
    const asset = await this.#feed.getDaemonAsset();
    const response = await fetch(asset.url);

    if (!response.ok) throw new Error(`${asset.url} responded with ${response.status}`);

    const content = Buffer.from(await response.arrayBuffer());
    const sha256 = createHash('sha256').update(content).digest('hex');

    if (sha256 !== asset.sha256.toLowerCase()) {
      throw new Error(`${asset.url} has the SHA-256 ${sha256} instead of ${asset.sha256}`);
    }

    const program = this.#store.createDownloadPath('greybel-daemon');

    await mkdir(this.#store.downloadsFolder, { recursive: true });
    await writeFile(program, content);
    await chmod(program, 0o755);

    return program;
  }

  #run(program: string, reportProgress: (message: string) => void): Promise<void> {
    return new Promise((resolve, reject) => {
      const child = spawn(program, ['toolchain', 'install', '--toolchains', this.#store.folder], {
        stdio: ['ignore', 'pipe', 'pipe'],
        windowsHide: true
      });
      const errors: string[] = [];
      let hasSpawnError = false;

      createInterface({ input: child.stdout }).on('line', reportProgress);
      createInterface({ input: child.stderr }).on('line', (line) => errors.push(line));
      child.once('error', (error) => {
        hasSpawnError = true;
        void ProgramBlock.explainSpawnError(program, error).then((message) => reject(new Error(message)));
      });
      child.once('close', (code, signal) => {
        if (hasSpawnError) return;
        if (code === 0) resolve();
        else
          reject(
            new Error(
              errors.join('\n').trim() ||
                `greybel-daemon toolchain install ${signal === null ? `exited with code ${code}` : `ended by ${signal}`}`
            )
          );
      });
    });
  }
}
