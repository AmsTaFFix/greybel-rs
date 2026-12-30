import { ChannelError } from '@typeport/duplex-transport';
import { ChannelRole, type DaemonSession, Program, RelayChannel, TaskKind } from 'greybel-daemon-client/web';
import { Documents, EditorChannel as DocumentsChannel, MemoryEditor } from 'greybel-documents-host-provider';
import { BuildFailure, Builds, type BuildResult, EditorChannel, EditorRouter, Transform } from 'greybel-builder';
import type { Project } from 'greybel-project';
import { URI } from 'vscode-uri';

import type { PageDaemon } from './daemon.js';
import type { ProjectFileManager } from './project-file-manager.js';

class SilentEditor extends EditorRouter {}

interface BuilderConnection {
  readonly session: DaemonSession;
  readonly builder: EditorChannel;
}

export class Builder {
  readonly #connection: Promise<BuilderConnection>;
  readonly #documents = new MemoryEditor();

  constructor(daemon: PageDaemon) {
    this.#connection = daemon
      .start({
        program: Program.Builder,
        kind: TaskKind.Build,
        title: 'Web editor builder',
        relays: [
          new RelayChannel({ channel: Builds.channelId, programRole: ChannelRole.Provider }),
          new RelayChannel({ channel: Documents.channelId, programRole: ChannelRole.Client })
        ]
      })
      .then((session) => {
        new DocumentsChannel(session.transport, { routers: [this.#documents] });

        return { session, builder: new EditorChannel(session.transport, { routers: [new SilentEditor()] }) };
      });
  }

  async transform(code: string, project: Project): Promise<string> {
    const { builder } = await this.#connection;

    return builder.send(new Transform({ code, transpile: project.createTranspileSettings() }));
  }

  async build(files: ProjectFileManager, entries: readonly string[], project: Project): Promise<BuildResult> {
    const { builder } = await this.#connection;

    this.#documents.files.clear();
    for (const [uri, code] of files.documents) this.#documents.files.set(uri, code);

    return builder.send(project.createBuild(entries.map((entry) => URI.parse(files.paths.resolveUri(entry)))));
  }

  close(): void {
    this.#connection.then(
      ({ session }) => session.close(),
      () => undefined
    );
  }

  describeFailure(error: unknown, operation: string): string {
    const failure = error instanceof ChannelError ? (error.failure as unknown) : undefined;

    if (failure instanceof BuildFailure.Invalid) {
      const locationSuffix = failure.location
        ? ` at line ${failure.location.line}, character ${failure.location.character}`
        : '';

      const path = failure.location?.uri ? this.#getPath(failure.location.uri) : undefined;
      const pathSuffix = path === undefined ? '' : ` in ${path}`;

      return `${operation} error${pathSuffix}: ${failure.message}${locationSuffix}`;
    }

    return error instanceof Error ? error.message : String(error);
  }

  #getPath(uri: string): string | undefined {
    return URL.canParse(uri) ? decodeURIComponent(new URL(uri).pathname.slice(1)) : undefined;
  }
}
