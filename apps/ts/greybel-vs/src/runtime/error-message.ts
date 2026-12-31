import vscode, { Uri } from 'vscode';
import { LibraryUri } from '../language-server/library-uri';

export interface ErrorLocation {
  readonly uri: string;
  readonly line: number;
  readonly character: number;
}

export class ErrorReporter {
  describeLocation(location: ErrorLocation): string {
    const uri = Uri.parse(location.uri);

    return `${uri.scheme === 'file' ? uri.fsPath : uri.toString()}:${location.line}:${location.character}`;
  }

  show(message: string, location?: ErrorLocation): void {
    if (!location) {
      vscode.window.showErrorMessage(message);

      return;
    }

    vscode.window
      .showErrorMessage(`${message} at ${this.describeLocation(location)}`, 'Go to error')
      .then(async (selection) => {
        if (selection !== 'Go to error') return;

        const position = new vscode.Position(location.line - 1, Math.max(location.character - 1, 0));
        const document = await vscode.workspace.openTextDocument(LibraryUri.parseProtocol(location.uri));

        vscode.window.showTextDocument(document, { selection: new vscode.Range(position, position) });
      });
  }
}
