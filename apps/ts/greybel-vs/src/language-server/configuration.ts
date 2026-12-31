import { LanguageServerSection, LanguageServerSettings, VsCodeSettingTable } from 'greybel-project';
import { JsonDecodeError, JsonReader, JsonValidationError } from '@typeport/typecast-json';
import vscode, { Disposable, Uri } from 'vscode';
import type { BaseLanguageClient, Middleware } from 'vscode-languageclient/lib/common/api';
import { DidChangeConfigurationNotification } from 'vscode-languageclient/lib/common/api';

import { SECTION } from '../settings/configuration';
import { BindingTable } from '../settings/binding';

/** Maps the extension settings named by the `vscode_*` tags of `schemas/language-server` to greybel-lsp's settings. */
export class LanguageServerConfiguration {
  readonly #bindings = new BindingTable(new VsCodeSettingTable(LanguageServerSettings));

  createMiddleware(): Middleware {
    return {
      workspace: {
        configuration: async (params, token, next) => {
          const results = await next(params, token);

          if (!Array.isArray(results)) return results;

          return params.items.map((item, index) =>
            item.section === LanguageServerSection.NAME
              ? this.createValue(item.scopeUri === undefined ? undefined : Uri.parse(item.scopeUri))
              : (results[index] as unknown)
          );
        }
      }
    };
  }

  /** `settings: null` makes the server request its settings again. */
  watch(client: BaseLanguageClient): Disposable {
    return vscode.workspace.onDidChangeConfiguration((event) => {
      if (!event.affectsConfiguration(SECTION)) return;

      void client.sendNotification(DidChangeConfigurationNotification.type, { settings: null });
    });
  }

  createValue(scope: Uri | undefined): unknown {
    const json = this.#bindings.readJson(vscode.workspace.getConfiguration(SECTION, scope));
    let settings: LanguageServerSettings;

    try {
      settings = LanguageServerSettings.readJson(JsonReader.createFromValue(json, { validates: true }));
    } catch (error) {
      if (!(error instanceof JsonDecodeError || error instanceof JsonValidationError)) throw error;

      void vscode.window.showWarningMessage(`The language server uses its default settings: ${error.message}`);
      settings = new LanguageServerSettings({});
    }

    return LanguageServerSection.createValue(settings);
  }
}
