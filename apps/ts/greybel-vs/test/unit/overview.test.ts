import * as assert from 'assert';
import type * as vscode from 'vscode';

import type { BuilderTaskRunner } from '../../src/builder/task-runner';
import type { WorldService } from '../../src/daemon/world';
import type { JobList } from '../../src/jobs/job-list';
import { Overview } from '../../src/overview/host/overview-view';
import type { ProjectReader } from '../../src/project/reader';
import { EventEmitter, Uri, commands } from './support/vscode';

describe('Overview', function () {
  let overview: Overview;

  beforeEach(function () {
    commands.calls.length = 0;
    overview = new Overview(
      { id: 'ayecue.greybel-vs', extensionUri: new Uri('/extension') } as unknown as vscode.Extension<unknown>,
      { records: [], onDidChange: new EventEmitter<void>().event } as unknown as JobList,
      {} as WorldService,
      undefined,
      {} as BuilderTaskRunner,
      { onDidChangeEntries: new EventEmitter<void>().event } as unknown as ProjectReader,
      { unavailability: 'unavailable', doctorUnavailability: 'unavailable', canInstall: false }
    );
  });

  afterEach(function () {
    overview.dispose();
  });

  it("should open the settings of the extension's id", async function () {
    await overview.receive({ type: 'openSettings' });

    assert.deepStrictEqual(commands.calls, [
      { command: 'workbench.action.openSettings', args: ['@ext:ayecue.greybel-vs'] }
    ]);
  });

  it('should create the launch configurations of the active project', async function () {
    await overview.receive({ type: 'createLaunchConfigurations' });

    assert.deepStrictEqual(commands.calls, [{ command: 'greybel.createLaunchConfigurations', args: [undefined] }]);
  });
});
