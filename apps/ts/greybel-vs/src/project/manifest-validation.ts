import { ManifestError, ManifestText, Project } from 'greybel-project';
import vscode, { Diagnostic, DiagnosticSeverity, Position, Range, type TextDocument } from 'vscode';

import { Feature } from '../feature';

export class ManifestValidation extends Feature {
  readonly #diagnostics = vscode.languages.createDiagnosticCollection('greybel.json');

  constructor() {
    super();
    this.register(
      this.#diagnostics,
      vscode.workspace.onDidOpenTextDocument((document) => this.#validate(document)),
      vscode.workspace.onDidChangeTextDocument((event) => this.#validate(event.document)),
      vscode.workspace.onDidCloseTextDocument((document) => this.#diagnostics.delete(document.uri))
    );

    for (const document of vscode.workspace.textDocuments) this.#validate(document);
  }

  #validate(document: TextDocument): void {
    if (!document.uri.path.endsWith(`/${Project.FILE_NAME}`)) return;

    try {
      new ManifestText(document.getText()).read();
      this.#diagnostics.delete(document.uri);
    } catch (error) {
      if (!(error instanceof ManifestError)) throw error;

      const position = new Position(error.line - 1, error.column - 1);
      const range = document.getWordRangeAtPosition(position, /"[^"]*"|[^\s,:{}[\]]+/) ?? new Range(position, position);

      this.#diagnostics.set(document.uri, [new Diagnostic(range, error.message, DiagnosticSeverity.Error)]);
    }
  }
}
