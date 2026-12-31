import * as assert from 'assert';
import { Project } from 'greybel-project';
import { URI } from 'vscode-uri';

import { SettingsSync } from '../../src/project/settings';
import { ReadRetry } from '../../src/workspace/read-retry';
import { Uri, window, workspace } from './support/vscode';

const MANIFEST = new Uri('/project/greybel.json');

const settle = () => new Promise((resolve) => setTimeout(resolve, 30));
const readManifest = () => JSON.parse(workspace.files.get(MANIFEST.path)!);

describe('SettingsSync', function () {
  let sync: SettingsSync;

  beforeEach(async function () {
    workspace.files.clear();
    workspace.settings.clear();
    sync = new SettingsSync(new ReadRetry(10));
  });

  afterEach(function () {
    sync.dispose();
  });

  it('should not write the change of its own update into greybel.json once the file changed again', async function () {
    workspace.files.set(MANIFEST.path, JSON.stringify({ entries: ['main.src'] }));
    sync.watch();
    await settle();
    workspace.fireConfigurationEvent();
    await settle();
    assert.strictEqual(workspace.settings.get('rootFile'), 'main.src');

    workspace.files.delete(MANIFEST.path);
    workspace.fireFileEvent(MANIFEST, 'delete');
    await settle();
    assert.strictEqual(workspace.settings.get('rootFile'), undefined);

    workspace.files.set(MANIFEST.path, JSON.stringify({ entries: ['main.src', 'tests.src'] }));
    workspace.fireConfigurationEvent();
    await settle();
    workspace.fireConfigurationEvent(['greybel.rootFile']);
    await settle();
    workspace.fireFileEvent(MANIFEST, 'create');
    await settle();

    assert.deepStrictEqual(readManifest(), { entries: ['main.src', 'tests.src'] });
    assert.strictEqual(workspace.settings.get('rootFile'), 'main.src');
  });

  it('should write a setting changed after its own update into greybel.json', async function () {
    workspace.files.set(MANIFEST.path, JSON.stringify({ run: { seed: 'file' } }));
    sync.watch();
    await settle();
    await workspace.getConfiguration('greybel').update('interpreter.seed', 'user');
    workspace.fireConfigurationEvent();
    await settle();

    assert.deepStrictEqual(readManifest(), { run: { seed: 'user' } });
    assert.strictEqual(workspace.settings.get('interpreter.seed'), 'user');
  });

  it('should launch a project without greybel.json with the key release delay of the settings', async function () {
    const document = URI.parse('file:///project/main.src');
    const launch = async () => {
      const project = await Project.open(document, {
        folder: URI.parse('file:///project'),
        fallback: sync.createManifest(undefined),
        read: () => Promise.resolve(undefined)
      });

      return project.createLaunch(document, project.createEnvironment()).keyReleaseDelay;
    };

    assert.strictEqual(await launch(), 300);
    await workspace.getConfiguration('greybel').update('interpreter.keyReleaseDelay', 150);
    assert.strictEqual(await launch(), 150);
  });

  it('should show the key release delay of greybel.json in the settings', async function () {
    workspace.files.set(MANIFEST.path, JSON.stringify({ run: { keyReleaseDelay: 450 } }));
    sync.watch();
    await settle();

    assert.strictEqual(workspace.settings.get('interpreter.keyReleaseDelay'), 450);
  });

  it('should warn once of each distinct error of an invalid greybel.json, with Go to error', async function () {
    const prefix = 'Settings sync skipped: greybel.json is invalid';
    const listWarnings = () =>
      window.notifications.map((notification) => [notification.severity, notification.message, ...notification.items]);
    const change = async (text: string) => {
      workspace.files.set(MANIFEST.path, text);
      workspace.fireFileEvent(MANIFEST, 'change');
      await settle();
    };

    window.notifications.length = 0;
    workspace.files.set(MANIFEST.path, '{ "entries": [');
    sync.watch();
    await settle();
    await change('{ "entries": [');
    await change('\n  []');

    assert.deepStrictEqual(listWarnings(), [
      ['warning', `${prefix}: line 1, column 15: the input ends before a value`, 'Go to error'],
      ['warning', `${prefix}: line 2, column 3: the file isn't a JSON object`, 'Go to error']
    ]);

    await change(JSON.stringify({ entries: ['main.src'] }));
    await change('{ "entries": [');

    assert.strictEqual(listWarnings().length, 3);
    assert.strictEqual(workspace.settings.get('rootFile'), 'main.src');
  });

  it('should not warn of a greybel.json that a program writes in steps', async function () {
    const text = JSON.stringify({ run: { seed: 'new' } });
    const write = async (part: string) => {
      workspace.files.set(MANIFEST.path, part);
      workspace.fireFileEvent(MANIFEST, 'change');
      await settle();
    };

    sync.dispose();
    sync = new SettingsSync(new ReadRetry(200));
    workspace.files.set(MANIFEST.path, JSON.stringify({ run: { seed: 'old' } }));
    sync.watch();
    await settle();
    window.notifications.length = 0;

    // Git and editors truncate the file, then write it.
    await write('');
    await write(text.slice(0, 10));
    await write(text);
    await new Promise((resolve) => setTimeout(resolve, 500));

    assert.deepStrictEqual(window.notifications, []);
    assert.strictEqual(workspace.settings.get('interpreter.seed'), 'new');
  });
});
