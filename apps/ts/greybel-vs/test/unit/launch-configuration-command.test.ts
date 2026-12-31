import * as assert from 'assert';
import { Project } from 'greybel-project';
import type * as vscode from 'vscode';
import { URI } from 'vscode-uri';

import { LaunchConfigurationCommand } from '../../src/debug/launch-configuration-command';
import type { ProjectReader } from '../../src/project/reader';
import { Uri, window, workspace } from './support/vscode';

const SOURCE = Uri.file('/project/src/main.src');
const FOLDER = workspace.workspaceFolders[0] as unknown as vscode.WorkspaceFolder;
const OWN = { type: 'greyscript', request: 'launch', name: 'Greybel: src/main.src', program: '${file}' };

function createReader(manifest: unknown): ProjectReader {
  return {
    readWithProfile: () =>
      Project.open(URI.file('/project/src/main.src'), {
        folder: URI.file('/project'),
        read: async (uri) =>
          manifest !== undefined && uri.path === '/project/greybel.json' ? JSON.stringify(manifest) : undefined
      })
  } as unknown as ProjectReader;
}

describe('LaunchConfigurationCommand', function () {
  let command: LaunchConfigurationCommand | undefined;

  beforeEach(function () {
    workspace.settings.clear();
    window.notifications.length = 0;
    window.openDocuments.length = 0;
  });

  afterEach(function () {
    command?.dispose();
  });

  it("should provide a launch configuration for each entry of the folder's greybel.json", async function () {
    command = new LaunchConfigurationCommand(createReader({ entries: ['src/main.src', 'tests.src'] }));

    assert.deepStrictEqual(
      (await command.provideDebugConfigurations(FOLDER)).map(({ name }) => name),
      ['Greybel: src/main.src', 'Greybel: tests.src']
    );
  });

  it('should provide no launch configuration without greybel.json', async function () {
    command = new LaunchConfigurationCommand(createReader(undefined));

    assert.deepStrictEqual(await command.provideDebugConfigurations(FOLDER), []);
  });

  it("should add the new entries' launch configurations to launch.json's own, and open launch.json", async function () {
    command = new LaunchConfigurationCommand(createReader({ entries: ['src/main.src', 'tests.src'] }));
    workspace.settings.set('configurations', [OWN]);

    await command.create(SOURCE as unknown as vscode.Uri);

    assert.deepStrictEqual(workspace.settings.get('configurations'), [
      OWN,
      { type: 'greyscript', request: 'launch', name: 'Greybel: tests.src', program: '${workspaceFolder}/tests.src' }
    ]);
    assert.strictEqual(workspace.settings.get('version'), '0.2.0');
    assert.deepStrictEqual(
      window.openDocuments.map(({ uri }) => uri.path),
      ['/project/.vscode/launch.json']
    );

    await command.create(SOURCE as unknown as vscode.Uri);

    assert.strictEqual((workspace.settings.get('configurations') as unknown[]).length, 2);
    assert.deepStrictEqual(
      window.notifications.map(({ severity }) => severity),
      ['information']
    );
  });

  it('should warn and write nothing without greybel.json', async function () {
    command = new LaunchConfigurationCommand(createReader(undefined));

    await command.create(SOURCE as unknown as vscode.Uri);

    assert.deepStrictEqual(window.notifications, [
      {
        severity: 'warning',
        message: "Couldn't create launch configurations: the project has no greybel.json.",
        items: ['Create greybel.json']
      }
    ]);
    assert.strictEqual(workspace.settings.has('configurations'), false);
    assert.deepStrictEqual(window.openDocuments, []);
  });

  it('should warn at the error of an invalid greybel.json', async function () {
    command = new LaunchConfigurationCommand({
      readWithProfile: () =>
        Project.open(URI.file('/project/src/main.src'), {
          folder: URI.file('/project'),
          read: async (uri) => (uri.path === '/project/greybel.json' ? '{ "entries": [' : undefined)
        })
    } as unknown as ProjectReader);

    await command.create(SOURCE as unknown as vscode.Uri);

    assert.deepStrictEqual(
      window.notifications.map(({ severity, items }) => ({ severity, items })),
      [{ severity: 'warning', items: ['Go to error'] }]
    );
    assert.strictEqual(workspace.settings.has('configurations'), false);
  });
});
