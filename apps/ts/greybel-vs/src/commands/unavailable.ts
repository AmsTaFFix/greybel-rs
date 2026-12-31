import vscode from 'vscode';

import { Feature } from '../feature';

export class UnavailableCommand extends Feature {
  constructor(command: string, message: string) {
    super();
    this.register(vscode.commands.registerCommand(command, () => void vscode.window.showErrorMessage(message)));
  }
}
