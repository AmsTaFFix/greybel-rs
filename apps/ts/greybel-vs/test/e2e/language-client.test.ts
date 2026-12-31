import * as assert from 'assert';
import * as vscode from 'vscode';

import { TIMEOUT, diagnosticsOf, fixture, hoverAt, openFixture, waitFor } from './support/workspace';

describe('language client', function () {
  this.timeout(TIMEOUT);

  it('should report the unresolved names of a document', async () => {
    const document = await openFixture('main.src');
    const diagnostics = await diagnosticsOf(document.uri);

    assert.deepStrictEqual(
      diagnostics.map((diagnostic) => diagnostic.message),
      ['Cannot find "nope".']
    );
  });

  it('should send the server its settings again when an extension setting changes', async () => {
    const document = await openFixture('main.src');
    const configuration = () => vscode.workspace.getConfiguration('greybel');
    const count = () => vscode.languages.getDiagnostics(document.uri).length;

    await diagnosticsOf(document.uri);
    await configuration().update('diagnostic', false, vscode.ConfigurationTarget.Workspace);

    try {
      await waitFor(
        'no diagnostics once they are off',
        () => count() === 0,
        () => String(count())
      );
    } finally {
      await configuration().update('diagnostic', undefined, vscode.ConfigurationTarget.Workspace);
    }

    await waitFor(
      'the diagnostics once they are on',
      () => count() === 1,
      () => String(count())
    );
  });

  it('should open a module Greybel ships from a definition, with hovers inside it', async () => {
    const main = fixture('library.src');

    await vscode.workspace.fs.writeFile(
      main,
      Buffer.from('#import greybel from "greybel:util"\nprint(greybel.init)\n')
    );

    try {
      const document = await vscode.workspace.openTextDocument(main);
      const position = new vscode.Position(1, 15);

      await vscode.window.showTextDocument(document);
      await waitFor(
        'the type of greybel.init',
        async () => (await hoverAt(document, position)).some((text) => text.includes('init: function(): number')),
        async () => JSON.stringify(await hoverAt(document, position))
      );

      const [definition] = await vscode.commands.executeCommand<(vscode.Location | vscode.LocationLink)[]>(
        'vscode.executeDefinitionProvider',
        document.uri,
        position
      );
      const target = definition instanceof vscode.Location ? definition.uri : definition?.targetUri;

      assert.strictEqual(target?.toString(), 'greybel:util.src');

      const module = await vscode.workspace.openTextDocument(target);

      await vscode.window.showTextDocument(module);
      await waitFor('the GreyScript language of the module', () => module.languageId === 'greyscript');
      assert.ok(module.getText().includes('export init = '), module.getText());

      const line = module
        .getText()
        .split('\n')
        .findIndex((text) => text.startsWith('export init'));

      await waitFor(
        'a hover inside the module',
        async () => (await hoverAt(module, new vscode.Position(line, 10))).some((text) => text.includes('init')),
        async () => JSON.stringify(await hoverAt(module, new vscode.Position(line, 10)))
      );
    } finally {
      await vscode.commands.executeCommand('workbench.action.closeAllEditors');
      await vscode.workspace.fs.delete(main);
    }
  });

  it('should open a library definition as GreyScript without reopening it', async () => {
    const main = fixture('library-definition.src');

    await vscode.workspace.fs.writeFile(main, Buffer.from('#import scene from "greybel:scene"\nc = scene.Scene\n'));

    const events: string[] = [];
    const listeners = [
      vscode.workspace.onDidOpenTextDocument((document) => events.push(`open ${document.uri} ${document.languageId}`)),
      vscode.workspace.onDidCloseTextDocument((document) => events.push(`close ${document.uri}`))
    ];

    try {
      const document = await vscode.workspace.openTextDocument(main);

      await vscode.window.showTextDocument(document);

      await waitFor(
        'the type of scene.Scene',
        async () => (await hoverAt(document, new vscode.Position(1, 12))).length > 0
      );

      const position = new vscode.Position(1, 12);
      const definitions = await vscode.commands.executeCommand<vscode.LocationLink[]>(
        'vscode.executeDefinitionProvider',
        document.uri,
        position
      );

      assert.deepStrictEqual(
        definitions.map((definition) => definition.targetUri.toString()),
        ['greybel:scene.src']
      );
      events.length = 0;
      // editor.action.revealDefinition does nothing while another application has the OS focus, so the test opens
      // the definition through the command it ends in.
      await vscode.commands.executeCommand(
        'editor.action.goToLocations',
        document.uri,
        position,
        definitions.map(
          (definition) =>
            new vscode.Location(definition.targetUri, definition.targetSelectionRange ?? definition.targetRange)
        ),
        'goto',
        ''
      );
      await waitFor(
        'the module in the active editor',
        () => vscode.window.activeTextEditor?.document.uri.toString() === 'greybel:scene.src'
      );
      await new Promise((resolve) => setTimeout(resolve, 2000));

      const libraryEvents = events.filter((event) => event.includes('greybel:scene'));

      assert.deepStrictEqual(libraryEvents, ['open greybel:scene.src greyscript'], events.join('\n'));
    } finally {
      for (const listener of listeners) listener.dispose();
      await vscode.commands.executeCommand('workbench.action.closeAllEditors');
      await vscode.workspace.fs.delete(main);
    }
  });

  it('should show the signature of a function from an include', async () => {
    const document = await openFixture('main.src');

    await diagnosticsOf(document.uri);

    const hover = await hoverAt(document, new vscode.Position(1, 7));

    assert.ok(
      hover.some((text) => text.includes('greet')),
      `hover: ${JSON.stringify(hover)}`
    );
  });

  it('should read a file created after the start, through the watcher the server registers', async () => {
    const main = fixture('watched.src');
    const library = fixture('watched-lib.src');
    const codesOf = (uri: vscode.Uri) =>
      vscode.languages
        .getDiagnostics(uri)
        .map(({ code }) => (typeof code === 'object' ? String(code.value) : String(code)));

    await vscode.workspace.fs.writeFile(main, Buffer.from('#include "watched-lib.src"\nprint later\n'));

    try {
      await vscode.window.showTextDocument(await vscode.workspace.openTextDocument(main));
      await waitFor(
        'the missing include',
        () => codesOf(main).includes('missing-import'),
        () => codesOf(main).join(', ')
      );
      await vscode.workspace.fs.writeFile(library, Buffer.from('later = 1\n'));
      await waitFor(
        'no problems once the include exists',
        () => codesOf(main).length === 0,
        () => codesOf(main).join(', ')
      );
    } finally {
      await vscode.commands.executeCommand('workbench.action.closeActiveEditor');
      await vscode.workspace.fs.delete(main);
      await vscode.workspace.fs.delete(library).then(undefined, () => undefined);
    }
  });

  for (const transfer of ['moved', 'copied'] as const) {
    it(`should read the files of a folder ${transfer} into the workspace`, async () => {
      const main = fixture(`${transfer}.src`);
      const sourceFolder = fixture(`.${transfer}-staging`);
      const folder = fixture(`${transfer}-folder`);
      const codesOf = (uri: vscode.Uri) =>
        vscode.languages
          .getDiagnostics(uri)
          .map(({ code }) => (typeof code === 'object' ? String(code.value) : String(code)));

      await vscode.workspace.fs.writeFile(vscode.Uri.joinPath(sourceFolder, 'lib.src'), Buffer.from('later = 1\n'));
      await vscode.workspace.fs.writeFile(main, Buffer.from(`#include "${transfer}-folder/lib.src"\nprint later\n`));

      try {
        await vscode.window.showTextDocument(await vscode.workspace.openTextDocument(main));
        await waitFor(
          'the missing include',
          () => codesOf(main).includes('missing-import'),
          () => codesOf(main).join(', ')
        );

        if (transfer === 'moved') await vscode.workspace.fs.rename(sourceFolder, folder);
        else await vscode.workspace.fs.copy(sourceFolder, folder);

        await waitFor(
          `no problems once the folder is ${transfer}`,
          () => codesOf(main).length === 0,
          () => codesOf(main).join(', ')
        );
      } finally {
        await vscode.commands.executeCommand('workbench.action.closeActiveEditor');
        for (const uri of [main, sourceFolder, folder]) {
          await vscode.workspace.fs.delete(uri, { recursive: true }).then(undefined, () => undefined);
        }
      }
    });
  }
});
