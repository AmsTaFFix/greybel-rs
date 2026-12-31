import { JsonWriter } from '@typeport/typecast-json';

import type { LanguageServerSettings } from './language-server.generated.js';

export class LanguageServerSection {
  static readonly NAME = 'greybel';

  static createValue(settings: LanguageServerSettings): unknown {
    const writer = new JsonWriter();

    settings.writeJson(writer);

    return JSON.parse(writer.getText()) as unknown;
  }
}
