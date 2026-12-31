import * as assert from 'assert';
import type * as vscode from 'vscode';

import { WorldFolder } from '../../src/daemon/world-folder';
import { FolderSetting } from '../../src/settings/folder-setting';
import { Uri } from './support/vscode';

const asUri = (uri: Uri) => uri as unknown as vscode.Uri;

describe('a folder setting', () => {
  it('should tell absolute Windows folders from relative ones', () => {
    const isAbsolute = (value: string) => new FolderSetting('folder', value, 'win32').isAbsolute;

    assert.deepStrictEqual(
      ['C:\\worlds', 'c:/worlds', '\\\\server\\share\\worlds', '//server/share', 'worlds', 'C:worlds', '~/worlds'].map(
        isAbsolute
      ),
      [true, true, true, true, false, false, false]
    );
  });

  it('should write a Windows folder with backslashes and an uppercase drive letter', () => {
    const resolve = (value: string) => new FolderSetting('folder', value, 'win32').resolve(undefined);

    assert.deepStrictEqual(['c:\\Games\\worlds', 'C:/Games/worlds', '\\\\server\\share\\worlds'].map(resolve), [
      'C:\\Games\\worlds',
      'C:\\Games\\worlds',
      '\\\\server\\share\\worlds'
    ]);
  });

  it('should resolve a relative Windows folder in the workspace folder', () => {
    const workspace = asUri(Uri.file('c:/projects/game'));

    assert.strictEqual(
      new FolderSetting('folder', 'saves\\..\\worlds/test', 'win32').resolve(workspace),
      'C:\\projects\\game\\worlds\\test'
    );
  });

  it('should refuse a Windows folder that depends on the current folder of a drive', () => {
    for (const value of ['\\worlds', 'C:worlds']) {
      assert.throws(() => new FolderSetting('folder', value, 'win32').resolve(asUri(Uri.file('c:/projects'))), {
        message:
          `folder is the folder "${value}", which depends on the current folder of a drive; use a full path or one ` +
          'relative to the workspace folder'
      });
    }
  });

  it('should resolve absolute and relative folders on macOS and Linux', function () {
    if (process.platform === 'win32') this.skip();

    const workspace = asUri(Uri.file('/projects/game'));

    assert.deepStrictEqual(
      [
        new FolderSetting('folder', '/data/worlds', 'linux').resolve(undefined),
        new FolderSetting('folder', 'saves/../worlds', 'darwin').resolve(workspace),
        new FolderSetting('folder', '~/worlds', 'darwin').resolve(workspace)
      ],
      ['/data/worlds', '/projects/game/worlds', '/projects/game/~/worlds']
    );
  });

  it('should name the setting of a relative folder without a workspace folder', () => {
    assert.throws(() => new FolderSetting('greybel.world.folder', 'worlds', 'linux').resolve(undefined), {
      message: 'greybel.world.folder is the relative folder "worlds", but no workspace folder is open'
    });
  });
});

describe('the world folder', () => {
  const workspace = asUri(Uri.file('c:/projects/game'));

  it('should prefer the setting to GREYBEL_WORLDS', () => {
    assert.strictEqual(
      new WorldFolder('worlds', 'D:\\worlds', 'win32').resolve(workspace),
      'C:\\projects\\game\\worlds'
    );
  });

  it('should use an absolute GREYBEL_WORLDS', () => {
    assert.strictEqual(new WorldFolder('', 'd:/worlds', 'win32').resolve(undefined), 'D:\\worlds');
  });

  it('should refuse a relative GREYBEL_WORLDS', () => {
    assert.throws(() => new WorldFolder('', 'worlds', 'win32').resolve(workspace), {
      message: 'GREYBEL_WORLDS is the relative folder "worlds"; set it to an absolute folder'
    });
  });

  it("should use the daemon's default folder without either", () => {
    assert.deepStrictEqual(
      [new WorldFolder('', undefined, 'win32').resolve(workspace), new WorldFolder('', '', 'linux').resolve(undefined)],
      [undefined, undefined]
    );
  });
});
