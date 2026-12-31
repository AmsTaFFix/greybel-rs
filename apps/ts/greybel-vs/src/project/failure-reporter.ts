import { Project, ProjectError } from 'greybel-project';
import vscode, { Uri } from 'vscode';

export class ProjectFailureReporter {
  static readonly GO_TO_ERROR = 'Go to error';

  static show(prefix: string, error: unknown): void {
    if (ProjectFailureReporter.showManifestError(prefix, error)) return;

    vscode.window.showErrorMessage(`${prefix}: ${error instanceof Error ? error.message : String(error)}`);
  }

  static showManifestError(prefix: string, error: unknown): boolean {
    const manifestError = ProjectFailureReporter.findManifestError(error);

    if (manifestError === undefined) return false;

    const uri = Uri.parse(manifestError.uri);

    vscode.window
      .showWarningMessage(
        `${prefix}: ${vscode.workspace.asRelativePath(uri)} is invalid: ${manifestError.reason}`,
        ProjectFailureReporter.GO_TO_ERROR
      )
      .then(async (selection) => {
        if (selection !== ProjectFailureReporter.GO_TO_ERROR) return;

        const position = new vscode.Position(manifestError.line - 1, Math.max(manifestError.column - 1, 0));

        await vscode.window.showTextDocument(uri, { selection: new vscode.Range(position, position) });
      });

    return true;
  }

  static findManifestError(error: unknown): ProjectError | undefined {
    return error instanceof ProjectError && error.uri.endsWith(`/${Project.FILE_NAME}`) ? error : undefined;
  }
}

export class DistinctFailureReporter {
  readonly #prefix: string;
  readonly #messages = new Map<string, string>();

  constructor(prefix: string) {
    this.#prefix = prefix;
  }

  show(error: unknown): void {
    const key = ProjectFailureReporter.findManifestError(error)?.uri ?? '';
    const message = error instanceof Error ? error.message : String(error);

    if (this.#messages.get(key) === message) return;
    this.#messages.set(key, message);
    ProjectFailureReporter.show(this.#prefix, error);
  }

  clear(manifestUri: string | undefined): void {
    this.#messages.delete('');
    if (manifestUri === undefined) return;
    this.#messages.delete(manifestUri);
  }
}
