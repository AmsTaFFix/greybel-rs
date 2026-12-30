import {
  Breakpoint,
  InitializedEvent,
  LoggingDebugSession,
  OutputEvent,
  Scope,
  Source,
  StackFrame,
  StoppedEvent,
  TerminatedEvent,
  Thread
} from '@vscode/debugadapter';
import { DebugProtocol } from '@vscode/debugprotocol';
import { ChannelError, ChannelErrorKind } from '@typeport/duplex-transport';
import type { ControlledTask } from 'greybel-daemon-client/web';
import type { Project } from 'greybel-project';
import {
  Continue,
  EditorRouter,
  Evaluate,
  EvaluationFailure,
  Exit,
  LaunchFailure,
  HookVersionNotice,
  LogMessage,
  Pause,
  ProfileReport,
  ResizeTerminal,
  Scopes,
  PROFILE_FUNCTIONS,
  SetBreakpoints,
  SetVariable,
  SourceBreakpoint,
  SourceLocation,
  StackTrace,
  Step,
  StepMode,
  StopReason,
  TerminalArea,
  Terminate,
  Variables,
  type StopNotice
} from 'greybel-runtime';
import vscode, { Uri } from 'vscode';
import { URI } from 'vscode-uri';

import type { JobDetail } from '../jobs/job';
import type { JobHandle, JobList } from '../jobs/job-list';
import type { Preview } from '../preview/panel';
import { PreviewSource } from '../preview/source-list';
import type { ProjectReader } from '../project/reader';
import { RuntimeConnection } from '../runtime/connection';
import type { RunWindowFactory } from '../script-window/run-window-manager';
import { ErrorReporter } from '../runtime/error-message';
import { Configuration } from '../settings/configuration';
import { Environment } from '../settings/greybel-vs.generated';
import type { HookVersionWarning } from '../setup/hook-version-warning';
import { GameSetupPrompt } from '../setup/prompt';
import { LibraryUri } from '../language-server/library-uri';

const THREAD = 1;
const CONFIGURATION_TIMEOUT = 2000;

interface LaunchConfiguration extends DebugProtocol.LaunchRequestArguments {
  program: string;
  noDebug?: boolean;
  stopOnEntry?: boolean;
  profile?: boolean;
  manifestProfile?: string;
}

const STOP_REASONS: Record<StopReason, string> = {
  [StopReason.Entry]: 'entry',
  [StopReason.Breakpoint]: 'breakpoint',
  [StopReason.Debugger]: 'breakpoint',
  [StopReason.Step]: 'step',
  [StopReason.Pause]: 'pause'
};

export function readManifestProfile(manifestProfile: unknown): string | undefined {
  return typeof manifestProfile === 'string' && manifestProfile !== '' ? manifestProfile : undefined;
}

export function parseUri(path: string): Uri {
  return /^[a-z][\w+.-]+:/i.test(path) && !/^[a-z]:[\\/]/i.test(path) ? Uri.parse(path) : Uri.file(path);
}

export class RuntimeDebugSession extends LoggingDebugSession {
  readonly #connection: RuntimeConnection;
  readonly #projects: ProjectReader;
  readonly #preview: Preview;
  #previewSource: PreviewSource | undefined;
  readonly #errorReporter = new ErrorReporter();
  readonly #jobs: JobList;
  readonly #configurationDonePromise: Promise<void>;

  #completeConfiguration!: () => void;
  #isOver = false;
  #job: JobHandle | undefined;

  constructor(
    task: ControlledTask,
    projects: ProjectReader,
    preview: Preview,
    warning: HookVersionWarning,
    jobs: JobList,
    windows: RunWindowFactory
  ) {
    super();
    this.#projects = projects;
    this.#preview = preview;
    this.#jobs = jobs;
    this.setDebuggerLinesStartAt1(true);
    this.setDebuggerColumnsStartAt1(true);

    this.#connection = new RuntimeConnection(
      task,
      new RuntimeEventReporter(this, warning),
      { show: (entries) => this.#previewSource?.show(entries) },
      windows
    );
    this.#configurationDonePromise = new Promise((resolve) => {
      this.#completeConfiguration = resolve;
    });
  }

  protected override initializeRequest(
    response: DebugProtocol.InitializeResponse,
    _args: DebugProtocol.InitializeRequestArguments
  ): void {
    response.body = {
      ...response.body,
      supportsConfigurationDoneRequest: true,
      supportsEvaluateForHovers: false,
      supportsConditionalBreakpoints: true,
      supportsHitConditionalBreakpoints: true,
      supportsLogPoints: true,
      supportsSetVariable: true,
      supportsTerminateRequest: true,
      supportsRestartRequest: false
    };
    this.sendResponse(response);
    this.sendEvent(new InitializedEvent());
  }

  protected override configurationDoneRequest(
    response: DebugProtocol.ConfigurationDoneResponse,
    args: DebugProtocol.ConfigurationDoneArguments
  ): void {
    super.configurationDoneRequest(response, args);
    this.#completeConfiguration();
  }

  protected override async launchRequest(
    response: DebugProtocol.LaunchResponse,
    args: LaunchConfiguration
  ): Promise<void> {
    await Promise.race([
      this.#configurationDonePromise,
      new Promise((resolve) => setTimeout(resolve, CONFIGURATION_TIMEOUT))
    ]);

    const entry = parseUri(args.program);
    const config = new Configuration(entry);
    const manifestProfile = readManifestProfile(args.manifestProfile);
    let project: Project;

    try {
      project = await this.#projects.read(entry, manifestProfile);
    } catch (error) {
      this.sendErrorResponse(response, 1, error instanceof Error ? error.message : String(error));

      return;
    }

    const params = await this.#getParams(config, project);
    const settings = config.getSettings();
    const environment = project.createEnvironment(
      settings.interpreter.environmentType === Environment.InGame ? settings.interpreter.port : undefined
    );

    const name = vscode.workspace.asRelativePath(entry);
    const details: JobDetail[] = [
      { label: 'Entry', value: name },
      { label: 'Mode', value: args.noDebug ? 'Run' : 'Debug' },
      {
        label: 'Environment',
        value:
          settings.interpreter.environmentType === Environment.InGame
            ? `Grey Hack, port ${settings.interpreter.port}`
            : `Simulated, seed ${project.manifest.run.seed}, ${settings.daemon.port === 0 ? 'own world' : 'shared world'}`
      },
      { label: 'greybel.json profile', value: manifestProfile ?? (settings.profile || 'Base') },
      { label: 'Parameters', value: params.join(' ') || 'None' },
      { label: 'Profiling', value: args.profile ? 'On' : 'Off' }
    ];

    this.#previewSource = this.#preview.createSource(name, project.lineLimits);
    this.#previewSource.attachScreenReader(this.#connection.page);
    this.#connection.page.setLineLimits(project.lineLimits);
    this.sendResponse(response);

    const job = this.#jobs.start({
      kind: args.noDebug ? 'run' : 'debug',
      title: `${args.noDebug ? 'Running' : 'Debugging'} ${name}`,
      details,
      outputSource: this.#previewSource.id,
      rerun: {
        kind: 'debug',
        folder: vscode.workspace.getWorkspaceFolder(entry)?.uri.toString(),
        configuration: {
          ...Object.fromEntries(Object.entries(args).filter(([key]) => !key.startsWith('__'))),
          type: 'greyscript',
          name,
          request: 'launch',
          noDebug: args.noDebug ?? false,
          profile: args.profile ?? false
        }
      }
    });

    this.#job = job;

    const stopListener = job.cancellation.onCancellationRequested(() => this.#terminate());
    const isGameRun = settings.interpreter.environmentType === Environment.InGame;
    // Grey Hack sizes an in-game run's terminal, so its preview follows the page's terminal.
    const previewSize = isGameRun ? undefined : await this.#preview.awaitTerminalSize();
    // A simulated program lays out for the terminal size it starts with, so one that starts without a measured preview
    // retains the default size, which a preview opened later centers.
    const terminalSize = previewSize ?? PreviewSource.DEFAULT_TERMINAL_SIZE;
    const resizeListener =
      previewSize === undefined
        ? undefined
        : this.#preview.onDidResizeTerminal(
            (size) => void this.#connection.runtime.send(new ResizeTerminal({ size: new TerminalArea(size) }))
          );

    this.#previewSource.setTerminalSize(previewSize === undefined && !isGameRun ? terminalSize : undefined);

    try {
      const exit = await this.#connection.awaitStartup(
        this.#connection.runtime.send(
          project.createLaunch(URI.from(entry), environment, {
            debug: !args.noDebug,
            stopOnEntry: args.stopOnEntry ?? false,
            profileFlags: args.profile ? PROFILE_FUNCTIONS : undefined,
            params,
            terminalSize: { ...terminalSize }
          })
        )
      );

      this.#report(exit, config);
      job.addDetail({ label: 'Frames', value: String(this.#connection.page.updateCount) });
      await this.#previewSource.readScreen();
      job.setOutput(this.#previewSource.store());
      if (exit instanceof Exit.Crash) {
        job.addDetail({ label: 'Ended', value: `Crashed: ${exit.message}` });
        job.finish('failure', exit.message);
      } else {
        job.addDetail({ label: 'Ended', value: exit instanceof Exit.Termination ? 'Stopped' : 'Exited' });
        job.finish(exit instanceof Exit.Termination ? 'cancellation' : 'success');
      }
    } catch (error) {
      const message = this.#reportLaunchFailure(error, config);

      job.setOutput(this.#previewSource.store());
      job.addDetail({ label: 'Ended', value: `Failed to start: ${message}` });
      job.finish('failure', message);
    } finally {
      this.#job = undefined;
      this.#previewSource.end();
      stopListener.dispose();
      resizeListener?.dispose();
    }

    this.#isOver = true;
    this.sendEvent(new TerminatedEvent());
  }

  protected override async setBreakPointsRequest(
    response: DebugProtocol.SetBreakpointsResponse,
    args: DebugProtocol.SetBreakpointsArguments
  ): Promise<void> {
    const sourceBreakpoints = (args.breakpoints ?? []).map(
      (breakpoint) =>
        new SourceBreakpoint({
          line: this.convertClientLineToDebugger(breakpoint.line),
          condition: breakpoint.condition || undefined,
          hitCondition: breakpoint.hitCondition || undefined,
          logMessage: breakpoint.logMessage || undefined
        })
    );
    const uri = LibraryUri.toProtocol(parseUri(args.source.path ?? '')).toString();
    const sendUnverifiedBreakpoints = (): void => {
      response.body = {
        breakpoints: sourceBreakpoints.map(
          (breakpoint) => new Breakpoint(false, this.convertDebuggerLineToClient(breakpoint.line))
        )
      };
      this.sendResponse(response);
    };

    if (this.#isOver) {
      sendUnverifiedBreakpoints();

      return;
    }

    try {
      const breakpoints = await this.#connection.awaitStartup(
        this.#connection.runtime.send(new SetBreakpoints({ uri, breakpoints: sourceBreakpoints }))
      );

      response.body = {
        breakpoints: breakpoints.map((breakpoint) => {
          const clientBreakpoint: DebugProtocol.Breakpoint = new Breakpoint(
            breakpoint.verified,
            this.convertDebuggerLineToClient(breakpoint.line)
          );

          if (breakpoint.message) clientBreakpoint.message = breakpoint.message;

          return clientBreakpoint;
        })
      };
      this.sendResponse(response);
    } catch (error) {
      if (this.#isOver) {
        sendUnverifiedBreakpoints();

        return;
      }

      this.sendErrorResponse(response, { id: 3, format: String(error), showUser: false });
    }
  }

  protected override threadsRequest(response: DebugProtocol.ThreadsResponse): void {
    response.body = { threads: [new Thread(THREAD, 'main')] };
    this.sendResponse(response);
  }

  protected override async stackTraceRequest(
    response: DebugProtocol.StackTraceResponse,
    _args: DebugProtocol.StackTraceArguments
  ): Promise<void> {
    const frames = await this.#inspectOrDefault(() => this.#connection.runtime.send(new StackTrace()), []);

    response.body = {
      stackFrames: frames.map((frame) => {
        const location = frame.location;

        return location
          ? new StackFrame(
              frame.id,
              frame.name,
              this.#createSource(location.uri),
              this.convertDebuggerLineToClient(location.line),
              this.convertDebuggerColumnToClient(location.character)
            )
          : new StackFrame(frame.id, frame.name);
      }),
      totalFrames: frames.length
    };
    this.sendResponse(response);
  }

  protected override async scopesRequest(
    response: DebugProtocol.ScopesResponse,
    args: DebugProtocol.ScopesArguments
  ): Promise<void> {
    const scopes = await this.#inspectOrDefault(
      () => this.#connection.runtime.send(new Scopes({ frame: args.frameId })),
      []
    );

    response.body = {
      scopes: scopes.map((scope) => new Scope(scope.name, scope.reference, scope.name === 'Globals'))
    };
    this.sendResponse(response);
  }

  protected override async variablesRequest(
    response: DebugProtocol.VariablesResponse,
    args: DebugProtocol.VariablesArguments
  ): Promise<void> {
    const variables = await this.#inspectOrDefault(
      () => this.#connection.runtime.send(new Variables({ reference: args.variablesReference })),
      []
    );

    response.body = {
      variables: variables.map((variable) => ({
        name: variable.name,
        value: variable.value,
        type: variable.typeName,
        variablesReference: variable.reference,
        evaluateName: variable.evaluateName
      }))
    };
    this.sendResponse(response);
  }

  protected override continueRequest(
    response: DebugProtocol.ContinueResponse,
    _args: DebugProtocol.ContinueArguments
  ): void {
    this.#connection.runtime.send(new Continue());
    response.body = { allThreadsContinued: true };
    this.sendResponse(response);
  }

  protected override nextRequest(response: DebugProtocol.NextResponse, _args: DebugProtocol.NextArguments): void {
    this.#step(StepMode.Over);
    this.sendResponse(response);
  }

  protected override stepInRequest(response: DebugProtocol.StepInResponse, _args: DebugProtocol.StepInArguments): void {
    this.#step(StepMode.Into);
    this.sendResponse(response);
  }

  protected override stepOutRequest(
    response: DebugProtocol.StepOutResponse,
    _args: DebugProtocol.StepOutArguments
  ): void {
    this.#step(StepMode.Out);
    this.sendResponse(response);
  }

  protected override pauseRequest(response: DebugProtocol.PauseResponse, _args: DebugProtocol.PauseArguments): void {
    this.#connection.runtime.send(new Pause());
    this.sendResponse(response);
  }

  protected override async evaluateRequest(
    response: DebugProtocol.EvaluateResponse,
    args: DebugProtocol.EvaluateArguments
  ): Promise<void> {
    try {
      const value = await this.#connection.runtime.send(new Evaluate({ code: args.expression }));

      response.body = {
        result: value?.value ?? '',
        type: value?.typeName,
        variablesReference: value?.reference ?? 0
      };
      this.sendResponse(response);
    } catch (error) {
      this.sendErrorResponse(response, { id: 1, format: this.#getEvaluationMessage(error), showUser: false });
    }
  }

  protected override async setVariableRequest(
    response: DebugProtocol.SetVariableResponse,
    args: DebugProtocol.SetVariableArguments
  ): Promise<void> {
    try {
      const variable = await this.#connection.runtime.send(
        new SetVariable({ reference: args.variablesReference, name: args.name, value: args.value })
      );

      response.body = {
        value: variable.value,
        type: variable.typeName,
        variablesReference: variable.reference
      };
      this.sendResponse(response);
    } catch (error) {
      this.sendErrorResponse(response, { id: 2, format: this.#getEvaluationMessage(error), showUser: true });
    }
  }

  protected override terminateRequest(
    response: DebugProtocol.TerminateResponse,
    _args: DebugProtocol.TerminateArguments
  ): void {
    this.#connection.page.end();
    this.#terminate();
    this.sendResponse(response);
  }

  /** A program that already ended has closed its channel and needs no termination. */
  #terminate(): void {
    try {
      this.#connection.runtime.send(new Terminate());
    } catch (error) {
      if (!(error instanceof ChannelError && error.kind === ChannelErrorKind.ChannelEnd)) throw error;
    }
  }

  protected override disconnectRequest(
    response: DebugProtocol.DisconnectResponse,
    _args: DebugProtocol.DisconnectArguments
  ): void {
    this.#isOver = true;
    this.#connection.close();
    this.sendResponse(response);
  }

  reportProfile(message: ProfileReport): void {
    this.#job?.setProfile({
      functions: message.functions.map((item) => ({
        name: item.name,
        location: item.location
          ? { uri: item.location.uri, line: item.location.line, character: item.location.character }
          : undefined,
        calls: item.calls,
        totalMicroseconds: Number(item.totalMicroseconds),
        selfMicroseconds: Number(item.selfMicroseconds),
        waitMicroseconds: Number(item.waitMicroseconds)
      }))
    });
  }

  reportLog(message: LogMessage): void {
    const event = new OutputEvent(`${message.text}\n`, 'console') as DebugProtocol.OutputEvent;

    if (message.location) {
      event.body.source = this.#createSource(message.location.uri);
      event.body.line = this.convertDebuggerLineToClient(message.location.line);
    }

    this.sendEvent(event);
  }

  reportStop(message: StopNotice): void {
    const event = new StoppedEvent(STOP_REASONS[message.reason], THREAD) as DebugProtocol.StoppedEvent;

    if (message.reason === StopReason.Debugger) event.body.description = 'Paused on debugger statement';
    this.sendEvent(event);
  }

  #step(mode: StepMode): void {
    this.#connection.runtime.send(new Step({ mode }));
  }

  async #inspectOrDefault<T>(request: () => Promise<T>, fallback: T): Promise<T> {
    try {
      return await request();
    } catch {
      return fallback;
    }
  }

  async #getParams(config: Configuration, project: Project): Promise<readonly string[]> {
    if (config.getSettings().interpreter.useDefaultArgs) return project.manifest.run.params;

    const text = await vscode.window.showInputBox({ title: 'Enter program arguments', ignoreFocusOut: true });

    return text && text.length > 0 ? text.split(' ') : [];
  }

  #report(exit: Exit, config: Configuration): void {
    if (!(exit instanceof Exit.Crash)) return;

    const stack = exit.stack.map((location) => `  at ${this.#errorReporter.describeLocation(location)}`).join('\n');

    this.#connection.page.printError(`Runtime error: ${exit.message}${stack ? `\n${stack}` : ''}`);
    if (config.getSettings().interpreter.silenceErrorPopups) return;
    this.#errorReporter.show(exit.message, exit.stack[0]);
  }

  #reportLaunchFailure(error: unknown, config: Configuration): string {
    const failure = error instanceof ChannelError ? error.failure : undefined;
    let message: string;
    let location: SourceLocation | undefined;

    if (failure instanceof LaunchFailure.Invalid) {
      message = failure.message;
      location = failure.location ?? undefined;
    } else if (failure instanceof LaunchFailure.Unavailable) {
      message = 'Grey Hack execution is not available here.';
    } else if (failure instanceof LaunchFailure.Unreachable) {
      message = failure.message;
    } else if (failure instanceof LaunchFailure.Busy) {
      message = 'A program is already active in this session.';
    } else {
      message = error instanceof Error ? error.message : String(error);
    }

    this.#connection.page.printError(`Could not start the program: ${message}`);
    if (config.getSettings().interpreter.silenceErrorPopups) return message;
    if (failure instanceof LaunchFailure.Unreachable) {
      void GameSetupPrompt.show(message);

      return message;
    }

    this.#errorReporter.show(message, location);

    return message;
  }

  #createSource(uri: string): Source {
    const location = LibraryUri.parseProtocol(uri);
    const name = location.path.split('/').pop() ?? uri;

    return new Source(name, location.scheme === 'file' ? location.fsPath : location.toString());
  }

  #getEvaluationMessage(error: unknown): string {
    const failure = error instanceof ChannelError ? error.failure : undefined;

    if (failure instanceof EvaluationFailure.CodeError) return failure.message;
    if (failure instanceof EvaluationFailure.ActiveProgram) return 'Pause the program before evaluation.';

    return String(error);
  }
}

class RuntimeEventReporter extends EditorRouter {
  readonly #session: RuntimeDebugSession;
  readonly #warning: HookVersionWarning;

  constructor(session: RuntimeDebugSession, warning: HookVersionWarning) {
    super();
    this.#session = session;
    this.#warning = warning;
  }

  override handleStopNotice(message: StopNotice): void {
    this.#session.reportStop(message);
  }

  override handleLogMessage(message: LogMessage): void {
    this.#session.reportLog(message);
  }

  override handleProfileReport(message: ProfileReport): void {
    this.#session.reportProfile(message);
  }

  override handleHookVersionNotice(notice: HookVersionNotice): void {
    this.#warning.show(notice);
  }
}
