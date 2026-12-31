import * as assert from 'assert';
import { Project } from 'greybel-project';
import type { WorkspaceFolder } from 'vscode';
import { URI } from 'vscode-uri';

import { LaunchConfigurationGenerator } from '../../src/debug/launch-configuration-generator';

const FOLDER = { uri: URI.file('/project'), name: 'project', index: 0 } as unknown as WorkspaceFolder;

function openProject(manifest: unknown, folder = '/project'): Promise<Project> {
  return Project.open(URI.file(`${folder}/main.src`), {
    folder: URI.file(folder),
    read: async (uri) => (uri.path === `${folder}/greybel.json` ? JSON.stringify(manifest) : undefined)
  });
}

describe('LaunchConfigurationGenerator', function () {
  it('should create a launch configuration for each entry', async function () {
    const project = await openProject({ entries: ['src/main.src', 'tests.src'] });

    assert.deepStrictEqual(LaunchConfigurationGenerator.create(project, FOLDER), [
      {
        type: 'greyscript',
        request: 'launch',
        name: 'Greybel: src/main.src',
        program: '${workspaceFolder}/src/main.src'
      },
      { type: 'greyscript', request: 'launch', name: 'Greybel: tests.src', program: '${workspaceFolder}/tests.src' }
    ]);
  });

  it("should name an entry by its path in the workspace folder, not in greybel.json's folder", async function () {
    const project = await openProject({ entries: ['src/main.src'] }, '/project/examples/doom');

    assert.deepStrictEqual(
      LaunchConfigurationGenerator.create(project, FOLDER).map(({ name, program }) => ({ name, program })),
      [{ name: 'Greybel: examples/doom/src/main.src', program: '${workspaceFolder}/examples/doom/src/main.src' }]
    );
  });

  it('should create a launch configuration for each entry, and for each entry and profile', async function () {
    const project = await openProject({
      entries: ['src/main.src', 'tests.src'],
      profiles: { wad: { run: { seed: 'wad' } }, release: { build: { output: 'release' } } }
    });

    assert.deepStrictEqual(
      LaunchConfigurationGenerator.create(project, FOLDER).map(({ name, manifestProfile }) => [name, manifestProfile]),
      [
        ['Greybel: src/main.src', undefined],
        ['Greybel: src/main.src (wad)', 'wad'],
        ['Greybel: src/main.src (release)', 'release'],
        ['Greybel: tests.src', undefined],
        ['Greybel: tests.src (wad)', 'wad'],
        ['Greybel: tests.src (release)', 'release']
      ]
    );
    assert.deepStrictEqual(LaunchConfigurationGenerator.create(project, FOLDER)[1], {
      type: 'greyscript',
      request: 'launch',
      name: 'Greybel: src/main.src (wad)',
      program: '${workspaceFolder}/src/main.src',
      manifestProfile: 'wad'
    });
  });

  it('should use the URI of an entry outside the file system', async function () {
    const folder = {
      uri: URI.parse('vscode-test-web://mount/'),
      name: 'mount',
      index: 0
    } as unknown as WorkspaceFolder;
    const project = await Project.open(URI.parse('vscode-test-web://mount/main.src'), {
      folder: URI.parse('vscode-test-web://mount/'),
      read: async (uri) => (uri.path === '/greybel.json' ? '{ "entries": ["main.src"] }' : undefined)
    });

    assert.deepStrictEqual(
      LaunchConfigurationGenerator.create(project, folder).map(({ name, program }) => ({ name, program })),
      [{ name: 'Greybel: main.src', program: 'vscode-test-web://mount/main.src' }]
    );
  });

  it('should select only the configurations whose name is new', async function () {
    const project = await openProject({ entries: ['src/main.src', 'tests.src'] });
    const user = { type: 'greyscript', request: 'launch', name: 'Greybel: src/main.src', program: 'mine.src' };

    assert.deepStrictEqual(
      LaunchConfigurationGenerator.selectNew(
        [user, 'invalid', null],
        LaunchConfigurationGenerator.create(project, FOLDER)
      ).map(({ name }) => name),
      ['Greybel: tests.src']
    );
    assert.deepStrictEqual(
      LaunchConfigurationGenerator.selectNew(
        LaunchConfigurationGenerator.create(project, FOLDER),
        LaunchConfigurationGenerator.create(project, FOLDER)
      ),
      []
    );
  });
});
