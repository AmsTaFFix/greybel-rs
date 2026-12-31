import vscode from 'vscode';

const SET_UP_LABEL = 'Set up Grey Hack';

export class GameSetupPrompt {
  static readonly COMMAND = 'greybel.setupGame';

  static async show(message: string, severity: 'error' | 'warning' = 'error'): Promise<void> {
    const showMessage = severity === 'error' ? vscode.window.showErrorMessage : vscode.window.showWarningMessage;
    const commands = await vscode.commands.getCommands(true);

    if (!commands.includes(GameSetupPrompt.COMMAND)) {
      showMessage(message);

      return;
    }

    if ((await showMessage(message, SET_UP_LABEL)) !== SET_UP_LABEL) return;

    await vscode.commands.executeCommand(GameSetupPrompt.COMMAND);
  }
}
