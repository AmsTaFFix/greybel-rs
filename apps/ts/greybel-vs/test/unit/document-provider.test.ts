import * as assert from 'assert';

import { WorkspaceDocumentProvider } from '../../src/workspace/document-provider';
import { RelativePattern, workspace } from './support/vscode';

describe('WorkspaceDocumentProvider', () => {
  beforeEach(() => {
    workspace.files.clear();
    workspace.fileSearches.length = 0;
  });

  it('should search only the folders among the paths, with one search', async () => {
    workspace.files.set('/project/tools/a/main.src', '');
    workspace.files.set('/project/tools/b{1}/lib.src', '');
    workspace.files.set('/project/target/build.o', '');

    await new WorkspaceDocumentProvider().findFolderFiles(
      ['/project/tools/a', '/project/target/build.o', '/project/tools/b{1}', '/project/missing'],
      '**/*.{src,gs,ms}',
      '**/{node_modules,.*}/**'
    );

    assert.deepStrictEqual(workspace.fileSearches, [
      {
        include: new RelativePattern(workspace.workspaceFolders[0]!.uri, '{tools/a,tools/b[{]1[}]}/**/*.{src,gs,ms}'),
        exclude: '**/{node_modules,.*}/**'
      }
    ]);
  });

  it('should run no search without a folder', async () => {
    workspace.files.set('/project/target/build.o', '');

    await new WorkspaceDocumentProvider().findFolderFiles(['/project/target/build.o'], '**/*.src');

    assert.deepStrictEqual(workspace.fileSearches, []);
  });

  it('should search many folders in a few groups', async () => {
    const folders = Array.from({ length: 120 }, (_, index) => `/project/out/${index}`);

    for (const folder of folders) workspace.files.set(`${folder}/main.src`, '');

    await new WorkspaceDocumentProvider().findFolderFiles(folders, '**/*.src');

    assert.strictEqual(workspace.fileSearches.length, 3);
  });
});
