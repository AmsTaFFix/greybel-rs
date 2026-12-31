import vscode from 'vscode';

import { Feature } from '../feature';
import { SNIPPETS } from './snippets.generated';

export class SnippetCommand extends Feature {
  constructor() {
    super();
    this.register(vscode.commands.registerCommand('greybel.snippets', () => this.#open()));
  }

  async #open(): Promise<void> {
    const names = Object.keys(SNIPPETS);
    const snippetName = await vscode.window.showQuickPick(names);

    if (snippetName && snippetName in SNIPPETS) {
      const document = await vscode.workspace.openTextDocument({
        language: 'greyscript',
        content: SNIPPETS[snippetName]
      });

      vscode.window.showTextDocument(document);

      return;
    }

    vscode.window.showErrorMessage(`Cannot find snippet. Available snippets: ${names.join(', ')}`);
  }
}
