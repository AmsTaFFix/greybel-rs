import { GameSetupPrompt } from './prompt';

/** Shows one warning per window and message-hook version pair. */
export class HookVersionWarning {
  readonly #noticeKeys = new Set<string>();

  show({ version, targetVersion }: { readonly version: string; readonly targetVersion: string }): void {
    const key = `${version} ${targetVersion}`;

    if (this.#noticeKeys.has(key)) return;
    this.#noticeKeys.add(key);

    void GameSetupPrompt.show(
      `Grey Hack's message hook is version ${version}, and this Greybel uses ${targetVersion}. Greybel continues, but install the message hook again to update it.`,
      'warning'
    );
  }
}
