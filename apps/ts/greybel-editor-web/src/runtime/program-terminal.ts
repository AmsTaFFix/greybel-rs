import type { ProfileReport, SourceLocation, StopNotice } from 'greybel-runtime';

import type { ScriptWindowLayer } from '../components/script-window.js';
import type { PageDaemon } from '../daemon.js';
import type { PathResolver } from '../project/paths.js';
import { DebugState } from './debug-state.js';
import type { WasmLoader } from '../wasm.js';
import { RuntimeSession } from './session.js';
import { Terminal } from './terminal.js';
import type { WorldService } from './world.js';

export type ProgramState = 'idle' | 'running' | 'stopped';

export interface SourcePosition {
  readonly path: string;
  readonly line: number;
}

export type ProgramMode = 'run' | 'debug';

export interface ProgramTerminalListener {
  onChange(terminal: ProgramTerminal): void;
  onStop(terminal: ProgramTerminal): void;
}

export class ProgramTerminal {
  readonly name: string;
  readonly canvas: HTMLCanvasElement;
  readonly terminal: Terminal;

  script: string | undefined;
  profile: string | undefined;
  isProfileActive = false;
  isTerminalExtensionActive = true;
  profileReport: ProfileReport | undefined;

  state: ProgramState = 'idle';
  stopPosition: SourcePosition | undefined;
  framePosition: SourcePosition | undefined;
  readonly debug = new DebugState();
  output = '';

  #session: RuntimeSession;
  readonly #listener: ProgramTerminalListener;
  readonly #daemon: PageDaemon;
  readonly #paths: PathResolver;

  constructor(
    name: string,
    world: WorldService,
    listener: ProgramTerminalListener,
    wasm: WasmLoader,
    daemon: PageDaemon,
    paths: PathResolver,
    windows: ScriptWindowLayer
  ) {
    this.name = name;
    this.#listener = listener;
    this.#daemon = daemon;
    this.#paths = paths;
    this.canvas = document.createElement('canvas');
    this.canvas.className = 'terminal';
    this.canvas.title = "Click to type the program's input";
    this.terminal = new Terminal(
      this.canvas,
      (text) => {
        this.output = text;
        listener.onChange(this);
      },
      wasm,
      windows
    );
    this.#session = this.#open(world);
  }

  get session(): RuntimeSession {
    return this.#session;
  }

  reconnect(world: WorldService): void {
    this.terminal.cancelRead();
    this.terminal.closeWindow();
    this.#session.close();
    this.#session = this.#open(world);
    this.setState('idle');
  }

  setState(state: ProgramState, mode?: ProgramMode): void {
    this.state = state;
    if (state !== 'stopped') {
      this.stopPosition = undefined;
      this.framePosition = undefined;
      this.debug.clearStop();
    }

    if (mode === 'debug') this.debug.start();
    if (state === 'idle') this.debug.finish();
    this.#listener.onChange(this);
  }

  selectFrame(location: SourceLocation | undefined): void {
    const path = location === undefined ? undefined : this.#paths.resolvePath(location.uri);

    this.framePosition = path === undefined || location === undefined ? undefined : { path, line: location.line };
    this.#listener.onChange(this);
  }

  close(): void {
    this.#session.close();
    this.terminal.close();
    this.canvas.remove();
  }

  #open(world: WorldService): RuntimeSession {
    const session: RuntimeSession = new RuntimeSession(
      this.terminal,
      {
        onStop: (notice) => this.#stop(notice),
        onLog: (message) => {
          const locationPrefix = message.location ? `${session.describeLocation(message.location)}: ` : '';

          this.terminal.printLine(`${locationPrefix}${message.text}`);
          this.debug.addEntry('log', `${locationPrefix}${message.text}`);
        },
        onProfile: (report) => {
          this.profileReport = report;
          this.#listener.onChange(this);
        }
      },
      world,
      this.#daemon,
      this.#paths
    );

    return session;
  }

  #stop(notice: StopNotice): void {
    const path = notice.location ? this.#paths.resolvePath(notice.location.uri) : undefined;

    this.state = 'stopped';
    this.stopPosition = path === undefined || !notice.location ? undefined : { path, line: notice.location.line };
    this.framePosition = undefined;
    this.debug.recordStop(notice.reason, notice.location ?? undefined);
    this.#listener.onStop(this);
    this.#listener.onChange(this);
  }
}
