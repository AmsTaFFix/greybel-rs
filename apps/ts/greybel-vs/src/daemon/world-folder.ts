import type * as vscode from 'vscode';

import { FolderSetting } from '../settings/folder-setting';

export class WorldFolder {
  static readonly SETTING = 'greybel.world.folder';
  static readonly VARIABLE = 'GREYBEL_WORLDS';

  constructor(
    readonly settingFolder: string,
    readonly environmentFolder: string | undefined,
    readonly platform: NodeJS.Platform = process.platform
  ) {}

  resolve(workspaceFolder: vscode.Uri | undefined): string | undefined {
    if (this.settingFolder !== '') {
      return new FolderSetting(WorldFolder.SETTING, this.settingFolder, this.platform).resolve(workspaceFolder);
    }

    if (this.environmentFolder === undefined || this.environmentFolder === '') return undefined;

    const environmentSetting = new FolderSetting(WorldFolder.VARIABLE, this.environmentFolder, this.platform);

    if (!environmentSetting.isAbsolute) {
      throw new Error(
        `${WorldFolder.VARIABLE} is the relative folder "${this.environmentFolder}"; set it to an absolute folder`
      );
    }

    return environmentSetting.resolve(undefined);
  }
}
