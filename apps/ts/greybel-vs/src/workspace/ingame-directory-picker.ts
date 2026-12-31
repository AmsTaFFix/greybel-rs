import vscode, { Uri } from 'vscode';

import type { Configuration } from '../settings/configuration';

export class IngameDirectoryPicker {
  readonly #config: Configuration;

  constructor(config: Configuration) {
    this.#config = config;
  }

  async resolveDirectory(directory: string): Promise<Uri> {
    if (this.#config.getSettings().transpiler.ingameDirectoryPrompt) {
      const customDirectory = await vscode.window.showInputBox({
        title: 'Enter the in-game directory',
        value: directory,
        ignoreFocusOut: true
      });

      if (customDirectory != null && customDirectory !== '') return Uri.file(customDirectory);
    }

    return Uri.file(directory);
  }
}
