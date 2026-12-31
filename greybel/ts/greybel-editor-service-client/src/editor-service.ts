import { JsonReader, JsonWriter } from '@typeport/typecast-json';

import { ErrorResponse, SavedWorkspace, type Workspace } from './editor-service.generated.js';

export class EditorServiceError extends Error {}

export class EditorService {
  readonly #url: string;

  constructor(url: string) {
    this.#url = url;
  }

  /** Stores `workspace`, or finds the stored one with the same files. */
  async saveWorkspace(workspace: Workspace): Promise<SavedWorkspace> {
    const writer = new JsonWriter();

    workspace.writeJson(writer);

    return this.#readWorkspace(
      await fetch(`${this.#url}/workspaces`, {
        method: 'POST',
        body: writer.getText(),
        headers: { 'Content-Type': 'application/json' }
      })
    );
  }

  async findWorkspace(id: string): Promise<SavedWorkspace> {
    return this.#readWorkspace(await fetch(`${this.#url}/workspaces/${encodeURIComponent(id)}`));
  }

  async #readWorkspace(response: Response): Promise<SavedWorkspace> {
    const text = await response.text();

    if (!response.ok) throw new EditorServiceError(this.#readMessage(text, response.status));

    try {
      return SavedWorkspace.readJson(JsonReader.parse(text, { validates: true }));
    } catch (error) {
      throw new EditorServiceError(`The response isn't a workspace: ${String(error)}`);
    }
  }

  #readMessage(text: string, status: number): string {
    try {
      return ErrorResponse.readJson(JsonReader.parse(text)).message;
    } catch {
      return `status ${status}`;
    }
  }
}
