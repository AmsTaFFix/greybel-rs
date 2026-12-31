import { ChannelError } from '@typeport/duplex-transport';

import type { ProgramDispatcher } from '../daemon/dispatcher';
import { DoctorFailure, EditorChannel, EditorRouter, type Progress } from './doctor.client.generated';

class ProgressEditor extends EditorRouter {
  readonly #reportProgress: (text: string) => void;

  constructor(reportProgress: (text: string) => void) {
    super();
    this.#reportProgress = reportProgress;
  }

  override handleProgress(progress: Progress): void {
    this.#reportProgress(progress.text);
  }
}

export class DoctorClient {
  readonly #dispatcher: ProgramDispatcher;

  constructor(dispatcher: ProgramDispatcher) {
    this.#dispatcher = dispatcher;
  }

  /** The daemon may not have this window's `GREY_HACK_PATH`. */
  static resolveGameFolder(folder?: string): string | undefined {
    return folder ?? (process.env.GREY_HACK_PATH || undefined);
  }

  async send<T>(
    request: (channel: EditorChannel) => Promise<T>,
    reportProgress: (text: string) => void = () => {}
  ): Promise<T> {
    const task = await this.#dispatcher.startDoctor();
    const { session } = task;
    const channel = new EditorChannel(session.transport, { routers: [new ProgressEditor(reportProgress)] });

    try {
      return await task.awaitStartup(channel, request(channel));
    } catch (error) {
      const failure = error instanceof ChannelError ? error.failure : undefined;

      if (failure instanceof DoctorFailure.Failure || failure instanceof DoctorFailure.Unavailable) {
        throw new Error(failure.message);
      }

      throw error;
    } finally {
      channel.close();
      session.close();
    }
  }
}
