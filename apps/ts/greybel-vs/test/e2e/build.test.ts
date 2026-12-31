import * as assert from 'assert';
import { SourceMapIndex } from 'greybel-builder';
import { JsonReader } from '@typeport/typecast-json';
import * as vscode from 'vscode';

import type { FeatureContainer } from '../../src/feature-container';
import {
  editorWith,
  ENTRY,
  FILE_EVENT_TIMEOUT_MS,
  FILE_EVENT_WAIT_MS,
  OUTPUT,
  PACK_IMAGE,
  waitForFiles,
  writeWithEvent
} from './support/build';
import { MANIFEST, removeManifest, writeManifest } from './support/project';
import { extensionUnderTest } from './support/webview';
import { TIMEOUT, fixture, openFixture, waitFor } from './support/workspace';

describe('building and transforming in the builder', function () {
  this.timeout(TIMEOUT);

  before(async () => {
    const config = vscode.workspace.getConfiguration('greybel');

    await config.update('transpiler.buildType', 'Default', vscode.ConfigurationTarget.Workspace);
    await config.update('transpiler.installer.active', true, vscode.ConfigurationTarget.Workspace);
  });

  after(async () => {
    const config = vscode.workspace.getConfiguration('greybel');

    await config.update('transpiler.buildType', undefined, vscode.ConfigurationTarget.Workspace);
    await config.update('transpiler.installer.active', undefined, vscode.ConfigurationTarget.Workspace);
    await removeManifest();
    await vscode.workspace.fs.delete(fixture(OUTPUT), { recursive: true }).then(undefined, () => undefined);
    await vscode.commands.executeCommand('workbench.action.closeAllEditors');
  });

  it("should beautify the editor's code", async () => {
    const editor = await editorWith('a=1\nif a==1 then print("one")');
    const edit = new Promise<void>((resolve) => {
      const listener = vscode.workspace.onDidChangeTextDocument(({ document }) => {
        if (document !== editor.document) return;
        listener.dispose();
        resolve();
      });
    });

    await vscode.commands.executeCommand('greybel.beautify.write');
    await edit;

    assert.strictEqual(editor.document.getText(), 'a = 1\nif a == 1 then print("one")');
  });

  it('should build a file with the files it imports, and its installer', async () => {
    await vscode.commands.executeCommand('greybel.buildFileFromContext', fixture(ENTRY));

    const output = fixture(`${OUTPUT}`);
    const entries = await waitForFiles(output, 4);
    const read = async (name: string) =>
      new TextDecoder().decode(await vscode.workspace.fs.readFile(vscode.Uri.joinPath(output, name)));
    const main = await read('entry.src');
    const sourceMaps = SourceMapIndex.readJson(
      JsonReader.parse(await read('.greybel-source-maps.json'), { validates: true })
    );

    assert.deepStrictEqual(entries.sort(), ['.greybel-source-maps.json', 'entry.src', 'installer0.src', 'lib.src']);
    assert.deepStrictEqual(Object.keys(sourceMaps.files).sort(), ['entry.src', 'lib.src']);
    assert.ok(
      sourceMaps.files['lib.src']!.sources.some((source) => source.endsWith('/lib.src')),
      JSON.stringify(sourceMaps.files['lib.src'])
    );

    assert.ok(/import_code\("\/root\/[^"]*\/lib\.src"\)/.test(main), main);

    const features = (await extensionUnderTest().activate()) as FeatureContainer;
    const first = features.jobs.records[0]!;

    assert.strictEqual(first.kind, 'build');
    assert.strictEqual(first.details.find((detail) => detail.label === 'Entries')?.value, ENTRY);
    assert.strictEqual(first.details.find((detail) => detail.label === 'Files')?.value, 'entry.src, lib.src');
    assert.ok(/^\d+ characters$/.test(first.details.find((detail) => detail.label === 'Largest file')?.value ?? ''));
    assert.strictEqual(first.details.find((detail) => detail.label === 'Installer files')?.value, 'installer0.src');
    assert.deepStrictEqual(first.rerun, { kind: 'build', entries: [fixture(ENTRY).toString()], profile: undefined });

    await features.overview.rerun(first.id);

    const second = features.jobs.records[0]!;

    assert.notStrictEqual(second.id, first.id);
    assert.strictEqual(second.outcome, 'success');
    assert.deepStrictEqual(second.rerun, first.rerun);
  });

  it('should build on a change while watching, also once watching is turned off and on again', async function () {
    this.timeout(FILE_EVENT_TIMEOUT_MS);

    const config = vscode.workspace.getConfiguration('greybel');
    const features = (await extensionUnderTest().activate()) as FeatureContainer;
    const lib = fixture('project/lib.src');
    const text = await vscode.workspace.fs.readFile(lib);
    const listBuilds = () => features.jobs.records.filter((record) => record.kind === 'build');
    const lastId = listBuilds()[0]?.id ?? -1;

    await writeManifest({ entries: [ENTRY] });
    await openFixture(ENTRY);

    try {
      await config.update('transpiler.watch', true, vscode.ConfigurationTarget.Workspace);
      await config.update('transpiler.watch', false, vscode.ConfigurationTarget.Workspace);
      await config.update('transpiler.watch', true, vscode.ConfigurationTarget.Workspace);
      await vscode.workspace.fs.delete(fixture(OUTPUT), { recursive: true }).then(undefined, () => undefined);
      await writeWithEvent(lib, text);
      await waitFor('a watched build', () => listBuilds().some((record) => record.id > lastId && record.outcome));

      const build = listBuilds()[0]!;

      assert.strictEqual(build.outcome, 'success', build.message);
      assert.deepStrictEqual((await waitForFiles(fixture(OUTPUT), 4)).sort(), [
        '.greybel-source-maps.json',
        'entry.src',
        'installer0.src',
        'lib.src'
      ]);
    } finally {
      await config.update('transpiler.watch', undefined, vscode.ConfigurationTarget.Workspace);
      await removeManifest();
    }
  });

  it('should skip a watched build with a warning while greybel.json is invalid', async function () {
    this.timeout(TIMEOUT + 4 * FILE_EVENT_WAIT_MS);

    const config = vscode.workspace.getConfiguration('greybel');
    const features = (await extensionUnderTest().activate()) as FeatureContainer;
    const lib = fixture('project/lib.src');
    const text = await vscode.workspace.fs.readFile(lib);
    const listBuilds = () => features.jobs.records.filter((record) => record.kind === 'build');
    const window = vscode.window as { -readonly [K in keyof typeof vscode.window]: (typeof vscode.window)[K] };
    const { showWarningMessage } = window;
    const warnings: string[] = [];

    window.showWarningMessage = (async (message: string) => {
      warnings.push(message);

      return undefined;
    }) as typeof window.showWarningMessage;
    await writeManifest({ entries: [ENTRY] });
    await openFixture(ENTRY);

    try {
      await config.update('transpiler.watch', true, vscode.ConfigurationTarget.Workspace);
      await writeWithEvent(fixture(MANIFEST), new TextEncoder().encode('{ "entries": ['));

      const lastId = listBuilds()[0]?.id ?? -1;
      const listSkips = () => warnings.filter((warning) => warning.startsWith('Watch build skipped'));

      await writeWithEvent(lib, text);
      await waitFor('a watch warning', () => listSkips().length > 0);
      // Watch builds are debounced by 1 s.
      await new Promise((resolve) => setTimeout(resolve, 3000));

      assert.strictEqual(listSkips().length, 1, listSkips().join('\n'));
      assert.ok(
        /^Watch build skipped: greybel\.json is invalid: line 1, column \d+: .+$/.test(listSkips()[0]!),
        listSkips()[0]
      );
      assert.deepStrictEqual(
        listBuilds().filter((record) => record.id > lastId),
        []
      );

      await writeWithEvent(fixture(MANIFEST), new TextEncoder().encode(JSON.stringify({ entries: [ENTRY] })));
      await writeWithEvent(lib, text);
      await waitFor('a watched build', () => listBuilds().some((record) => record.id > lastId && record.outcome));

      const build = listBuilds()[0]!;

      assert.strictEqual(build.outcome, 'success', build.message);
    } finally {
      window.showWarningMessage = showWarningMessage;
      await config.update('transpiler.watch', undefined, vscode.ConfigurationTarget.Workspace);
      await removeManifest();
    }
  });

  it('should build a watched pack project once for a change', async function () {
    this.timeout(FILE_EVENT_TIMEOUT_MS);

    const config = vscode.workspace.getConfiguration('greybel');
    const features = (await extensionUnderTest().activate()) as FeatureContainer;
    const lib = fixture('project/lib.src');
    const text = await vscode.workspace.fs.readFile(lib);
    const listBuilds = () => features.jobs.records.filter((record) => record.kind === 'build');

    await vscode.workspace.fs.writeFile(fixture('pack/art/a.png'), PACK_IMAGE);
    await vscode.workspace.fs.writeFile(fixture('pack/palette.txt'), new TextEncoder().encode('0000ff ff0000'));
    await writeManifest({
      entries: [ENTRY],
      build: {
        pack: [
          {
            files: ['pack/art/*.png'],
            palette: 'pack/palette.txt',
            output: 'art.pak',
            module: 'pack/art.src',
            level: 9
          }
        ]
      }
    });
    await openFixture(ENTRY);

    const moduleWatcher = vscode.workspace.createFileSystemWatcher(
      new vscode.RelativePattern(vscode.workspace.workspaceFolders![0]!, 'pack/art.src')
    );
    let hasModuleEvent = false;

    moduleWatcher.onDidCreate(() => (hasModuleEvent = true));
    moduleWatcher.onDidChange(() => (hasModuleEvent = true));

    try {
      await vscode.commands.executeCommand('greybel.buildFileFromContext', fixture(ENTRY));
      await waitForFiles(fixture('pack'), 3);
      // A late event for the module the first build writes would start the watched build without the change.
      await waitFor("the event for the first build's pack module", () => hasModuleEvent, undefined, FILE_EVENT_WAIT_MS);

      const firstId = listBuilds()[0]!.id;

      await config.update('transpiler.watch', true, vscode.ConfigurationTarget.Workspace);
      await writeWithEvent(lib, text);
      await waitFor('a watched build', () => listBuilds().some((record) => record.id > firstId && record.outcome));
      await new Promise((resolve) => setTimeout(resolve, 3000));

      assert.deepStrictEqual(
        listBuilds()
          .filter((record) => record.id > firstId)
          .map((record) => record.outcome),
        ['success']
      );
    } finally {
      moduleWatcher.dispose();
      await config.update('transpiler.watch', undefined, vscode.ConfigurationTarget.Workspace);
      await removeManifest();
      await vscode.workspace.fs.delete(fixture('pack'), { recursive: true }).then(undefined, () => undefined);
    }
  });

  it('should build bundled assets into bundle parts and their generated module', async () => {
    const encoder = new TextEncoder();
    const entry = fixture('bundle/main.src');

    await vscode.workspace.fs.writeFile(
      entry,
      encoder.encode('#import assets from "assets.src"\nprint(assets.read("bundle/data/a.txt"))')
    );
    await vscode.workspace.fs.writeFile(fixture('bundle/data/a.txt'), encoder.encode('#..#'));
    await vscode.workspace.fs.writeFile(fixture('bundle/data/b.txt'), encoder.encode('#.#'));
    await writeManifest({
      build: { assets: { files: ['bundle/data/*.txt'], bundle: { module: 'bundle/assets.src' } } }
    });

    try {
      await vscode.commands.executeCommand('greybel.buildFileFromContext', entry);
      await waitForFiles(fixture('bundle'), 3);

      const assets = await waitForFiles(fixture(`${OUTPUT}/assets`), 1);
      const module = new TextDecoder().decode(await vscode.workspace.fs.readFile(fixture('bundle/assets.src')));

      assert.strictEqual(assets.length, 1, assets.join(', '));
      assert.ok(/^\.greybel-bundle-\w{5}\.1$/.test(assets[0]!), assets[0]);
      assert.ok(module.includes('"bundle/data/b.txt"'), module);
    } finally {
      await removeManifest();
      // greybel.json's asset patterns are mirrored into the folder settings, which a project without it would use.
      await vscode.workspace
        .getConfiguration('greybel')
        .update('transpiler.assets.files', undefined, vscode.ConfigurationTarget.Workspace);
      await vscode.workspace.fs.delete(fixture('bundle'), { recursive: true }).then(undefined, () => undefined);
    }
  });
});
