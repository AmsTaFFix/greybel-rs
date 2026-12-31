import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'fs';
import { tmpdir } from 'os';
import { dirname, join } from 'path';
import * as vscode from 'vscode';

import { NativeDaemon } from '../../../src/daemon/native';
import { ExtensionToolchain } from '../../../src/daemon/toolchain/installation';
import { DoctorClient } from '../../../src/doctor/client';
import type { PanelEvent, SetupState } from '../../../src/setup/messages';
import { StatusReportText } from '../../../src/setup/report-text';
import type { StatusReport } from '../../../src/doctor/greyhack-setup.generated';
import { SetupSession } from '../../../src/setup/session';
import { SetupTool } from '../../../src/setup/tool';

export class FakeGame {
  readonly folder = mkdtempSync(join(tmpdir(), 'greybel-vs-setup-'));
  readonly #previous = process.env.GREY_HACK_PATH;

  constructor(files: readonly string[]) {
    for (const file of ['Grey Hack.app/Contents/Resources/Data/Managed/.keep', ...files]) {
      mkdirSync(dirname(this.path(file)), { recursive: true });
      writeFileSync(this.path(file), '');
    }

    process.env.GREY_HACK_PATH = this.folder;
  }

  path(file: string): string {
    return join(this.folder, file);
  }

  remove(): void {
    if (this.#previous === undefined) {
      delete process.env.GREY_HACK_PATH;
    } else {
      process.env.GREY_HACK_PATH = this.#previous;
    }

    rmSync(this.folder, { recursive: true, force: true });
  }
}

type Window = typeof vscode.window;

export class ErrorMessageStub {
  readonly errors: string[] = [];
  readonly #window = vscode.window as { -readonly [K in keyof Window]: Window[K] };
  readonly #original = vscode.window.showErrorMessage;

  constructor() {
    this.#window.showErrorMessage = (async (message: string) => {
      this.errors.push(message);

      return undefined;
    }) as Window['showErrorMessage'];
  }

  restore(): void {
    this.#window.showErrorMessage = this.#original;
  }
}

export class SessionRecorder {
  readonly events: PanelEvent[] = [];
  readonly session = new SetupSession(
    new SetupTool(new DoctorClient(new NativeDaemon(new ExtensionToolchain().createNativeToolchain()).dispatcher)),
    (event) => this.events.push(event)
  );

  getEvents<T extends PanelEvent['type']>(type: T): Extract<PanelEvent, { type: T }>[] {
    return this.events.filter((event): event is Extract<PanelEvent, { type: T }> => event.type === type);
  }

  get state(): SetupState {
    const state = this.getEvents('state').at(-1)?.state;

    if (state === undefined) throw new Error('the session has sent no state');

    return state;
  }

  get report(): StatusReport | null {
    const { reportText } = this.state;

    return reportText === null ? null : StatusReportText.read(reportText);
  }
}
