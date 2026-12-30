import { ChannelError } from '@typeport/duplex-transport';
import { ChannelRole, type DaemonSession, Program, RelayChannel, TaskKind } from 'greybel-daemon-client/web';
import { Documents, EditorChannel as DocumentsChannel, MemoryEditor } from 'greybel-documents-host-provider';
import { Io, PageChannel } from 'greybel-io-web';
import {
  Continue,
  EditorChannel,
  EditorRouter,
  Evaluate,
  EvaluationFailure,
  Exit,
  LaunchFailure,
  Pause,
  ProfileReport,
  ResizeTerminal,
  Runtime,
  Scopes,
  SetBreakpoints,
  SetVariable,
  SourceBreakpoint,
  PROFILE_FUNCTIONS,
  StackTrace,
  Step,
  TerminalArea,
  Terminate,
  Variables,
  type Evaluation,
  type LogMessage,
  type Scope,
  type SourceLocation,
  type StackFrame,
  type StepMode,
  type StopNotice,
  type Variable
} from 'greybel-runtime';
import type { Project } from 'greybel-project';
import { LineLimits, Render, RichText, TerminalChannel, TerminalText } from 'greyhack-terminal-text';
import { URI } from 'vscode-uri';

import type { PageDaemon } from '../daemon.js';
import type { TerminalLineLimits } from '../project/manifest.js';
import type { PathResolver } from '../project/paths.js';
import { Terminal } from './terminal.js';
import type { WorldService } from './world.js';

const ANSI_COLOR = /\x1b\[[\d;]*m/g;

interface RuntimeConnection {
  readonly session: DaemonSession;
  readonly runtime: EditorChannel;
  readonly text: TerminalChannel;
}

export interface RunOptions {
  readonly documents: ReadonlyMap<string, string>;
  readonly entry: string;
  readonly project: Project;
  readonly seed: string;
  readonly isDebug: boolean;
  readonly isProfileEnabled: boolean;
  readonly isTerminalExtensionActive: boolean;
}

export interface SessionListener {
  onStop(notice: StopNotice): void;
  onLog(message: LogMessage): void;
  onProfile(report: ProfileReport): void;
}

class ListenerRouter extends EditorRouter {
  constructor(private readonly listener: SessionListener) {
    super();
  }

  override handleStopNotice(message: StopNotice): void {
    this.listener.onStop(message);
  }

  override handleLogMessage(message: LogMessage): void {
    this.listener.onLog(message);
  }

  override handleProfileReport(message: ProfileReport): void {
    this.listener.onProfile(message);
  }
}

export class RuntimeSession {
  readonly #channels: Promise<RuntimeConnection>;
  readonly #documents = new MemoryEditor();
  readonly #paths: PathResolver;
  readonly #terminal: Terminal;

  #lineLimits: TerminalLineLimits | undefined;

  constructor(
    terminal: Terminal,
    listener: SessionListener,
    world: WorldService,
    daemon: PageDaemon,
    paths: PathResolver
  ) {
    this.#paths = paths;
    this.#terminal = terminal;
    this.#channels = daemon
      .start({
        program: Program.Runtime,
        kind: TaskKind.Run,
        title: 'Web editor terminal',
        services: [world.createServiceUse()],
        relays: [
          new RelayChannel({ channel: Runtime.channelId, programRole: ChannelRole.Provider }),
          new RelayChannel({ channel: TerminalText.channelId, programRole: ChannelRole.Provider }),
          new RelayChannel({ channel: Io.channelId, programRole: ChannelRole.Client }),
          new RelayChannel({ channel: Documents.channelId, programRole: ChannelRole.Client })
        ]
      })
      .then((session) => {
        const page = new PageChannel(session.transport);

        page.use(terminal, terminal.createGui(page));
        new DocumentsChannel(session.transport, { routers: [this.#documents] });

        return {
          session,
          runtime: new EditorChannel(session.transport, { routers: [new ListenerRouter(listener)] }),
          text: new TerminalChannel(session.transport)
        };
      });
  }

  async run(options: RunOptions): Promise<Exit> {
    const { runtime } = await this.#channels;

    this.#lineLimits = options.project.lineLimits;

    this.#documents.files.clear();
    for (const [uri, code] of options.documents) this.#documents.files.set(uri, code);

    const { project } = options;
    const canvasSize = this.#terminal.getSize();
    // The terminal size must remain stable when the canvas is initially hidden.
    const terminalSize = canvasSize ?? Terminal.DEFAULT_SIZE;
    const removeResizeListener =
      canvasSize === undefined
        ? () => {}
        : this.#terminal.onResize((size) => void runtime.send(new ResizeTerminal({ size: new TerminalArea(size) })));

    this.#terminal.setTerminalSize(canvasSize === undefined ? terminalSize : undefined);

    try {
      return await runtime.send(
        project.createLaunch(
          URI.parse(this.#paths.resolveUri(options.entry)),
          project.createEnvironment(undefined, options.seed),
          {
            debug: options.isDebug,
            profileFlags: options.isProfileEnabled ? PROFILE_FUNCTIONS : undefined,
            terminalSize,
            features: options.isTerminalExtensionActive ? undefined : []
          }
        )
      );
    } finally {
      removeResizeListener();
    }
  }

  async renderPlainText(text: string): Promise<string> {
    const { text: renderer } = await this.#channels;
    const lineLimits = this.#lineLimits === undefined ? undefined : new LineLimits(this.#lineLimits);
    const { texts } = await renderer.send(new Render({ texts: [new RichText({ text, columns: 0, lineLimits })] }));

    return (texts[0] ?? '').replace(ANSI_COLOR, '');
  }

  /** One-based lines. */
  async setBreakpoints(uri: string, lines: readonly number[]): Promise<void> {
    await (
      await this.#channels
    ).runtime.send(
      new SetBreakpoints({
        uri,
        breakpoints: lines.map((line) => new SourceBreakpoint({ line }))
      })
    );
  }

  resume(): void {
    void this.#channels.then(({ runtime }) => runtime.send(new Continue()));
  }

  step(mode: StepMode): void {
    void this.#channels.then(({ runtime }) => runtime.send(new Step({ mode })));
  }

  pause(): void {
    void this.#channels.then(({ runtime }) => runtime.send(new Pause()));
  }

  terminate(): void {
    void this.#channels.then(({ runtime }) => runtime.send(new Terminate()));
  }

  getStackTrace(): Promise<StackFrame[]> {
    return this.#channels.then(({ runtime }) => runtime.send(new StackTrace()));
  }

  getScopes(frame: number): Promise<Scope[]> {
    return this.#channels.then(({ runtime }) => runtime.send(new Scopes({ frame })));
  }

  getVariables(reference: number): Promise<Variable[]> {
    return this.#channels.then(({ runtime }) => runtime.send(new Variables({ reference })));
  }

  setVariable(reference: number, name: string, value: string): Promise<Variable> {
    return this.#channels.then(({ runtime }) => runtime.send(new SetVariable({ reference, name, value })));
  }

  /** `null` for statements. */
  evaluate(code: string): Promise<Evaluation | null> {
    return this.#channels.then(({ runtime }) => runtime.send(new Evaluate({ code })));
  }

  close(): void {
    this.#channels.then(
      ({ session }) => session.close(),
      () => undefined
    );
  }

  describeLocation(location: SourceLocation): string {
    return `${this.describeLine(location)}:${location.character}`;
  }

  describeLine(location: SourceLocation): string {
    const file = this.#paths.resolvePath(location.uri) ?? location.uri;

    return `${file}:${location.line}`;
  }

  describeExit(exit: Exit): string | undefined {
    if (exit instanceof Exit.Crash) {
      const stack = exit.stack.map((location) => `\n  at ${this.describeLocation(location)}`).join('');

      return `Runtime error: ${exit.message}${stack}`;
    }

    if (exit instanceof Exit.Termination) return 'The program was stopped.';

    return undefined;
  }

  describeFailure(error: unknown): string {
    const failure = error instanceof ChannelError ? (error.failure as unknown) : undefined;

    if (failure instanceof LaunchFailure.Invalid) {
      return `Prepare error: ${failure.message}${failure.location ? ` at ${this.describeLocation(failure.location)}` : ''}`;
    }

    if (failure instanceof LaunchFailure.Busy) return 'A program runs already.';
    if (failure instanceof LaunchFailure.Unavailable || failure instanceof LaunchFailure.Unreachable) {
      return "Grey Hack can't be reached from the browser.";
    }

    if (failure instanceof EvaluationFailure.CodeError) return failure.message;
    if (failure instanceof EvaluationFailure.ActiveProgram) return 'The program runs: pause it first.';

    return error instanceof Error ? error.message : String(error);
  }
}
