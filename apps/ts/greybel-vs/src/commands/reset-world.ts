import vscode from 'vscode';

import type { WorldService } from '../daemon/world';
import { Feature } from '../feature';

export class ResetWorldCommand extends Feature {
  constructor(world: WorldService) {
    super();
    this.register(
      vscode.commands.registerCommand('greybel.resetWorld', () =>
        world.reset().catch((error: unknown) => {
          vscode.window.showErrorMessage(
            `The simulated world wasn't reset: ${error instanceof Error ? error.message : String(error)}`
          );
        })
      )
    );
  }
}
