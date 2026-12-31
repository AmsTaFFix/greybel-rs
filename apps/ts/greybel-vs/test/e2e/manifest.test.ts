import * as assert from 'assert';
import * as vscode from 'vscode';

import { FOLDER, read, stubReplacePrompt, waitForDiagnostics, write } from './support/new-manifest';
import { TIMEOUT, fixture } from './support/workspace';

describe('creating greybel.json', function () {
  this.timeout(TIMEOUT);

  afterEach(async () => {
    await vscode.commands.executeCommand('workbench.action.closeAllEditors');
    await vscode.workspace.fs.delete(fixture(FOLDER), { recursive: true }).then(undefined, () => undefined);
  });

  it("should start a folder's greybel.json with its main file as the entry", async () => {
    await write('main.src', 'print 1');
    await write('lib.src', 'x = 1');

    await vscode.commands.executeCommand('greybel.createManifest', fixture(FOLDER));

    assert.deepStrictEqual(JSON.parse(await read('greybel.json')), { entries: ['main.src'], run: { seed: 'test' } });
    assert.strictEqual(
      vscode.window.activeTextEditor?.document.uri.toString(),
      fixture(`${FOLDER}/greybel.json`).toString()
    );
  });

  it('should replace an existing greybel.json only once that is confirmed', async () => {
    await write('main.src', 'print 1');
    await write('greybel.json', '{}');

    const prompts = await stubReplacePrompt(undefined, () =>
      vscode.commands.executeCommand('greybel.createManifest', fixture(FOLDER))
    );

    assert.deepStrictEqual(prompts, [`${FOLDER}/greybel.json already exists. Replace it?`]);
    assert.strictEqual(await read('greybel.json'), '{}');

    await stubReplacePrompt('Replace', () => vscode.commands.executeCommand('greybel.createManifest', fixture(FOLDER)));

    assert.deepStrictEqual(JSON.parse(await read('greybel.json')).entries, ['main.src']);
  });

  it('should report what a greybel.json rejects at its line and column', async () => {
    await write('greybel.json', '{\n  "build": { "installers": {} }\n}');

    const document = await vscode.workspace.openTextDocument(fixture(`${FOLDER}/greybel.json`));
    const diagnostics = await waitForDiagnostics(document.uri);

    assert.deepStrictEqual(
      diagnostics.map((diagnostic) => [
        diagnostic.message,
        diagnostic.range.start.line,
        diagnostic.range.start.character
      ]),
      [["`build.installers` at line 2, column 14: `installers` isn't a field of `BuildSettings`", 1, 13]]
    );
  });
});
