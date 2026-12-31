import { JsonReader, JsonWriter } from '@typeport/typecast-json';

import { ProjectDocument } from './editor-service.generated.js';

export class ProjectDocumentText {
  static readonly MARKER = 'project';
  static readonly VERSION = 1;

  static write(entry: string, files: Readonly<Record<string, string>>): string {
    const writer = new JsonWriter();

    new ProjectDocument({
      entry,
      files: { ...files },
      greybel: ProjectDocumentText.MARKER,
      version: ProjectDocumentText.VERSION
    }).writeJson(writer);

    return writer.getText();
  }

  /** `undefined` for any other `text`. */
  static read(text: string): ProjectDocument | undefined {
    if (!text.startsWith('{')) return undefined;

    try {
      return ProjectDocument.readJson(JsonReader.parse(text, { validates: true }));
    } catch {
      return undefined;
    }
  }
}
