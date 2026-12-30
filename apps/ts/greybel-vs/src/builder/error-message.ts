import { ChannelError } from '@typeport/duplex-transport';
import { BuildFailure } from 'greybel-builder';
import vscode from 'vscode';

import { JobReplacement } from '../jobs/job';
import { ProjectFailureReporter } from '../project/failure-reporter';
import { ErrorReporter } from '../runtime/error-message';
import { GameSetupPrompt } from '../setup/prompt';

export class BuildFailureReporter {
  static readonly JOB_GROUP = 'build';
  static readonly UNAVAILABLE = 'Grey Hack import is not available here.';

  readonly #errorReporter = new ErrorReporter();

  describe(error: unknown): string {
    const failure = error instanceof ChannelError ? error.failure : undefined;

    if (failure instanceof BuildFailure.Invalid) {
      return failure.location
        ? `${failure.message} at ${this.#errorReporter.describeLocation(failure.location)}`
        : failure.message;
    }

    if (failure instanceof BuildFailure.Unreachable) return failure.message;
    if (failure instanceof BuildFailure.Unavailable) return BuildFailureReporter.UNAVAILABLE;

    return error instanceof Error ? error.message : String(error);
  }

  show(prefix: string, error: unknown): void {
    if (error instanceof JobReplacement) return;

    if (error instanceof vscode.CancellationError) {
      vscode.window.showInformationMessage(
        'Stopped the import into Grey Hack. Files the game created before stay in the game.'
      );

      return;
    }

    if (ProjectFailureReporter.showManifestError(prefix, error)) return;

    const failure = error instanceof ChannelError ? error.failure : undefined;

    if (failure instanceof BuildFailure.Invalid) {
      this.#errorReporter.show(failure.message, failure.location ?? undefined);
    } else if (failure instanceof BuildFailure.Unreachable) {
      void GameSetupPrompt.show(failure.message);
    } else if (failure instanceof BuildFailure.Unavailable) {
      vscode.window.showErrorMessage(BuildFailureReporter.UNAVAILABLE);
    } else {
      vscode.window.showErrorMessage(error instanceof Error ? error.message : String(error));
    }
  }
}
