import * as assert from 'assert';
import * as vscode from 'vscode';

import type { FeatureContainer } from '../../src/feature-container';
import { ENTRY, waitForFiles } from './support/build';
import { MANIFEST, isSyntaxOff, readManifest, readObfuscation, removeManifest, writeManifest } from './support/project';
import { extensionUnderTest } from './support/webview';
import { TIMEOUT, fixture, waitFor } from './support/workspace';

describe("the project's greybel.json", function () {
  this.timeout(TIMEOUT);

  const settings = () => vscode.workspace.getConfiguration('greybel', fixture(ENTRY));
  const workspaceValue = (key: string) => settings().inspect(key)?.workspaceValue;
  const awaitSettingsSync = () =>
    waitFor(
      'the workspace settings of autoCompile: false and installer.active: false',
      () => workspaceValue('autoCompile') === false && workspaceValue('transpiler.installer.active') === false
    );

  const workspaceSettingKeys = [
    'transpiler.obfuscation',
    'interpreter.seed',
    'autoCompile',
    'transpiler.installer.active',
    'rootFile'
  ];

  // After an interrupted run, a fixture workspace setting can retain its value. Updating a setting to that value fires
  // no change event, so synchronization does not run.
  before(async () => {
    await removeManifest();

    for (const key of workspaceSettingKeys)
      await settings().update(key, undefined, vscode.ConfigurationTarget.Workspace);
  });

  afterEach(async () => {
    await removeManifest();
    await waitFor('the synchronized workspace settings to be cleared', () =>
      workspaceSettingKeys.every((key) => workspaceValue(key) === undefined)
    );
    await vscode.workspace.fs.delete(fixture('dist'), { recursive: true }).then(undefined, () => undefined);
  });

  it("should get the workspace's settings, and lose them with them", async () => {
    await settings().update('transpiler.obfuscation', true, vscode.ConfigurationTarget.Workspace);

    await waitFor(
      'build.obfuscation: true in greybel.json',
      async () => readObfuscation(await readManifest()) === true
    );

    await settings().update('transpiler.obfuscation', undefined, vscode.ConfigurationTarget.Workspace);

    await waitFor(
      'build.obfuscation to leave greybel.json',
      async () => readObfuscation(await readManifest()) === undefined
    );
  });

  it('should write the booleans of greybel.syntax as booleans', async () => {
    await settings().update('syntax', { ternary: false }, vscode.ConfigurationTarget.Workspace);

    try {
      await waitFor('syntax.ternary: false in greybel.json', async () => isSyntaxOff(await readManifest(), 'ternary'));
    } finally {
      await settings().update('syntax', undefined, vscode.ConfigurationTarget.Workspace);
    }
  });

  it('should give its settings to the workspace, and take them away with them', async () => {
    await writeManifest({ run: { seed: 'synced' } });

    await waitFor(
      'the workspace setting interpreter.seed: synced',
      () => workspaceValue('interpreter.seed') === 'synced'
    );
    assert.deepStrictEqual(await readManifest(), { run: { seed: 'synced' } });

    await writeManifest({});

    await waitFor(
      'the workspace setting interpreter.seed to be cleared',
      () => workspaceValue('interpreter.seed') === undefined
    );
  });

  it('should keep every entry when the setting shows only the first', async () => {
    await writeManifest({ entries: ['main.src', 'tests.src'] });
    await waitFor('the workspace setting rootFile: main.src', () => workspaceValue('rootFile') === 'main.src');

    await settings().update('interpreter.seed', 'after', vscode.ConfigurationTarget.Workspace);
    await waitFor('greybel.json with run.seed: after', async () =>
      JSON.stringify(await readManifest()).includes('"seed":"after"')
    );

    assert.deepStrictEqual(await readManifest(), { entries: ['main.src', 'tests.src'], run: { seed: 'after' } });
  });

  it('should build as it says', async () => {
    await writeManifest({ build: { output: 'dist', autoCompile: false, installer: { active: false } } });
    await awaitSettingsSync();

    await vscode.commands.executeCommand('greybel.buildFileFromContext', fixture(ENTRY));

    const entries = await waitForFiles(fixture('dist'), 3);

    assert.deepStrictEqual(entries.sort(), ['.greybel-source-maps.json', 'entry.src', 'lib.src']);
  });

  it('should build with the settings of the selected profile', async () => {
    await writeManifest({
      build: { autoCompile: false, installer: { active: false } },
      profiles: { release: { build: { output: 'release' } } }
    });
    await awaitSettingsSync();
    await settings().update('profile', 'release', vscode.ConfigurationTarget.Workspace);

    try {
      await vscode.commands.executeCommand('greybel.buildFileFromContext', fixture(ENTRY));

      const entries = await waitForFiles(fixture('release'), 3);

      assert.deepStrictEqual(entries.sort(), ['.greybel-source-maps.json', 'entry.src', 'lib.src']);
      assert.deepStrictEqual(((await readManifest()) as { profiles?: unknown }).profiles, {
        release: { build: { output: 'release' } }
      });
    } finally {
      await settings().update('profile', undefined, vscode.ConfigurationTarget.Workspace);
      await vscode.workspace.fs.delete(fixture('release'), { recursive: true }).then(undefined, () => undefined);
    }
  });

  it("should show the active file's entry, profile and greybel.json in the Overview", async () => {
    const features = (await extensionUnderTest().activate()) as FeatureContainer;
    const project = () => features.overview.state.project;

    await vscode.window.showTextDocument(fixture(ENTRY));
    await waitFor(
      'the active file as the entry, without greybel.json',
      () => project()?.entry.path === ENTRY && project()?.manifest === null
    );

    await writeManifest({ entries: ['main.src'], profiles: { release: {} } });
    await settings().update('profile', 'release', vscode.ConfigurationTarget.Workspace);

    try {
      await waitFor(
        "greybel.json's entry and the selected profile",
        () =>
          project()?.entry.path === 'main.src' &&
          project()?.manifest?.path === MANIFEST &&
          project()?.profile === 'release'
      );
    } finally {
      await settings().update('profile', undefined, vscode.ConfigurationTarget.Workspace);
    }
  });

  it("should open Greybel's settings from the Overview's Project pane", async () => {
    const features = (await extensionUnderTest().activate()) as FeatureContainer;
    const getActiveTab = () => vscode.window.tabGroups.activeTabGroup.activeTab;

    await features.overview.receive({ type: 'openSettings' });

    try {
      await waitFor('the settings editor', () => getActiveTab()?.label === 'Settings');
    } finally {
      if (getActiveTab()?.label === 'Settings') await vscode.window.tabGroups.close(getActiveTab()!);
    }
  });

  it("should add a launch configuration for each entry from the Overview's Project pane without replacing launch.json's own", async () => {
    const features = (await extensionUnderTest().activate()) as FeatureContainer;
    const launchFile = fixture('.vscode/launch.json');
    const launch = () => vscode.workspace.getConfiguration('launch', fixture(ENTRY));
    const readNames = () => (launch().get<{ name: string }[]>('configurations') ?? []).map(({ name }) => name);
    const own = { type: 'greyscript', request: 'launch', name: 'Greybel: main.src', program: '${file}' };
    // launch.json changes go through VS Code's text models: once the command opens launch.json, a change of the file
    // behind its model makes later configuration writes, such as invalid-manifest.test.ts's, fail.
    const setup = new vscode.WorkspaceEdit();

    await writeManifest({ entries: ['main.src', ENTRY], profiles: { release: {} } });
    setup.createFile(launchFile, {
      overwrite: true,
      contents: new TextEncoder().encode(
        `{\n  // own\n  "version": "0.2.0",\n  "configurations": [${JSON.stringify(own)}]\n}\n`
      )
    });
    assert.ok(await vscode.workspace.applyEdit(setup));
    await vscode.window.showTextDocument(fixture(ENTRY));
    await waitFor('launch.json with its own configuration', () => readNames().join() === own.name);
    await waitFor('greybel.json in the Overview', () => features.overview.state.project?.manifest?.path === MANIFEST);

    try {
      await features.overview.receive({ type: 'createLaunchConfigurations' });
      await waitFor('the new configurations', () => readNames().length === 4);
      await waitFor(
        'launch.json in the active editor',
        () => vscode.window.activeTextEditor?.document.uri.toString() === launchFile.toString()
      );

      const entry = {
        type: 'greyscript',
        request: 'launch',
        name: `Greybel: ${ENTRY}`,
        program: fixture(ENTRY).scheme === 'file' ? `\${workspaceFolder}/${ENTRY}` : fixture(ENTRY).toString()
      };
      const names = [own.name, `${own.name} (release)`, entry.name, `${entry.name} (release)`];

      assert.deepStrictEqual(readNames(), names);
      assert.deepStrictEqual(launch().get<unknown[]>('configurations')?.[0], own);
      assert.deepStrictEqual(launch().get<unknown[]>('configurations')?.slice(2), [
        entry,
        { ...entry, name: `${entry.name} (release)`, manifestProfile: 'release' }
      ]);
      assert.ok(new TextDecoder().decode(await vscode.workspace.fs.readFile(launchFile)).includes('// own'));

      await features.overview.receive({ type: 'createLaunchConfigurations' });
      assert.deepStrictEqual(readNames(), names);
    } finally {
      await vscode.commands.executeCommand('workbench.action.closeAllEditors');
      await launch().update('configurations', undefined, vscode.ConfigurationTarget.WorkspaceFolder);
      await launch().update('version', undefined, vscode.ConfigurationTarget.WorkspaceFolder);
    }
  });

  it("should run the entry and use the profile selected in the Overview's Project pane", async () => {
    const features = (await extensionUnderTest().activate()) as FeatureContainer;
    const project = () => features.overview.state.project;
    const second = 'debug/main.src';

    await settings().update('interpreter.useDefaultArgs', true, vscode.ConfigurationTarget.Workspace);
    await writeManifest({ entries: ['main.src', second], profiles: { release: {} } });
    await vscode.window.showTextDocument(fixture('main.src'));
    await waitFor('both entries and the profile in the Overview', () => {
      const state = project();

      return state?.entries.length === 2 && state.profiles.includes('release') && state.entry.path === 'main.src';
    });

    try {
      await features.overview.receive({ type: 'selectEntry', uri: fixture(second).toString() });
      await waitFor('the second entry as the entry that runs', () => project()?.entry.path === second);

      await features.overview.receive({ type: 'run', command: 'greybel.debug.runRootFile' });
      await waitFor('a run of the second entry', () => {
        const job = features.jobs.records[0];

        return (
          job?.kind === 'run' &&
          job.outcome !== undefined &&
          job.details.find((detail) => detail.label === 'Entry')?.value === second
        );
      });

      await features.overview.receive({ type: 'selectProfile', profile: 'release' });
      await waitFor('the profile setting release', () => settings().get('profile') === 'release');
      await waitFor('the release profile in the Overview', () => project()?.profile === 'release');

      await features.overview.receive({ type: 'selectProfile', profile: null });
      await waitFor('no profile setting', () => settings().get('profile') === '');
    } finally {
      await features.overview.receive({ type: 'selectEntry', uri: fixture('main.src').toString() });
      await settings().update('profile', undefined, vscode.ConfigurationTarget.WorkspaceFolder);
      await settings().update('profile', undefined, vscode.ConfigurationTarget.Workspace);
      await settings().update('interpreter.useDefaultArgs', undefined, vscode.ConfigurationTarget.Workspace);
    }
  });

  it('should build only the entries checked in the Overview', async () => {
    const features = (await extensionUnderTest().activate()) as FeatureContainer;
    const project = () => features.overview.state.project;
    const allEntries = [fixture('main.src').toString(), fixture(ENTRY).toString()];

    await writeManifest({
      entries: ['main.src', ENTRY],
      build: { output: 'dist', autoCompile: false, installer: { active: false } }
    });
    await awaitSettingsSync();
    await vscode.window.showTextDocument(fixture(ENTRY));
    await waitFor('both entries to build', () => project()?.buildEntries.length === 2);

    try {
      await features.overview.receive({ type: 'selectBuildEntries', uris: [fixture(ENTRY).toString()] });
      await waitFor('only the second entry to build', () => project()?.buildEntries.length === 1);

      await features.overview.receive({ type: 'run', command: 'greybel.buildRootFile' });

      const job = features.jobs.records[0];

      assert.strictEqual(job?.kind, 'build');
      assert.strictEqual(job.outcome, 'success', job.message);
      assert.strictEqual(job.details.find((detail) => detail.label === 'Entries')?.value, ENTRY);
      assert.deepStrictEqual(job.rerun, { kind: 'build', entries: [fixture(ENTRY).toString()], profile: undefined });
      assert.deepStrictEqual((await waitForFiles(fixture('dist'), 3)).sort(), [
        '.greybel-source-maps.json',
        'entry.src',
        'lib.src'
      ]);
    } finally {
      await features.overview.receive({ type: 'selectBuildEntries', uris: allEntries });
    }
  });
});
