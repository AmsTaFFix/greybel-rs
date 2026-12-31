import vscode, { DiagnosticSeverity, TextEditor } from 'vscode';

import { Feature } from '../feature';

export class NextErrorCommand extends Feature {
  constructor() {
    super();
    this.register(
      vscode.commands.registerTextEditorCommand('greybel.gotoError', (editor) => this.#goToNextError(editor))
    );
  }

  #goToNextError(editor: TextEditor): void {
    const errors = vscode.languages
      .getDiagnostics(editor.document.uri)
      .filter((diagnostic) => diagnostic.severity === DiagnosticSeverity.Error)
      .sort((a, b) => a.range.start.compareTo(b.range.start));

    if (errors.length === 0) {
      vscode.window.showInformationMessage('No errors found.');

      return;
    }

    const cursor = editor.selection.start;
    const nextError = errors.find((error) => error.range.start.isAfter(cursor)) ?? errors[0];

    editor.selection = new vscode.Selection(nextError.range.start, nextError.range.end);
    editor.revealRange(nextError.range);
    vscode.window.showErrorMessage(nextError.message);
  }
}
