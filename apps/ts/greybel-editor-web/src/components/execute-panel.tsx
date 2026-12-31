import { useEffect, useMemo, useReducer, useRef, useState } from 'preact/hooks';

import type { ProjectEditor } from '../editor/view.js';
import type { ProjectFileManager } from '../project-file-manager.js';
import { MANIFEST_PATH } from '../project/content.js';
import { DEFAULT_SEED } from '../project/manifest.js';
import type { ProjectReader } from '../project/reader.js';
import { ProgramTerminal } from '../runtime/program-terminal.js';
import { WorldService } from '../runtime/world.js';
import { DebugPanel } from './debug/panel.js';
import { ProfileReportView } from './profile-table.js';
import { ScriptWindowLayer, ScriptWindowLayerView } from './script-window.js';
import { useServices } from './services.js';
import { usePartChanges } from './wasm-status.js';
import { Splitter } from './splitter.js';

const WAIT_TITLE = 'Loading the runtime...';

export interface ExecutePanelConfiguration {
  readonly editor: ProjectEditor;
  readonly files: ProjectFileManager;
  readonly projects: ProjectReader;
  readonly breakpointChanges: { current: ((path: string, lines: number[]) => void) | undefined };
  readonly onFailure: (message: string) => void;
}

interface TerminalGroup {
  readonly world: WorldService;
  readonly list: ProgramTerminal[];
  count: number;
}

export function ExecutePanel({ editor, files, projects, breakpointChanges, onFailure }: ExecutePanelConfiguration) {
  const containerRef = useRef<HTMLDivElement>(null);
  const terminalsRef = useRef<TerminalGroup | undefined>(undefined);
  const [currentTerminal, setCurrentTerminal] = useState<ProgramTerminal>();
  const [isWorldReady, setWorldReady] = useState(false);
  const currentTerminalRef = useRef<ProgramTerminal | undefined>(undefined);
  const [, refresh] = useReducer((count: number) => count + 1, 0);
  const { wasm, daemon } = useServices();
  const windows = useMemo(() => new ScriptWindowLayer(wasm), [wasm]);
  const isRuntimeReady = wasm.isReady('language server', 'daemon', 'runtime', 'world', 'terminal');

  usePartChanges();

  const showStop = (terminal: ProgramTerminal | undefined) =>
    editor.showStop(terminal?.stopPosition, terminal?.framePosition);

  const selectTerminal = (terminal: ProgramTerminal | undefined) => {
    currentTerminalRef.current = terminal;
    setCurrentTerminal(terminal);
    for (const other of terminalsRef.current?.list ?? []) other.canvas.hidden = other !== terminal;
    showStop(terminal);
  };

  const addTerminal = (): ProgramTerminal | undefined => {
    const terminals = terminalsRef.current;
    const container = containerRef.current;

    if (terminals === undefined || container === null) return undefined;

    let terminal: ProgramTerminal;

    try {
      terminal = new ProgramTerminal(
        `Terminal ${terminals.count + 1}`,
        terminals.world,
        {
          onChange: (target) => {
            if (target === currentTerminalRef.current) showStop(target);
            refresh(undefined);
          },
          onStop: (target) => selectTerminal(target)
        },
        wasm,
        daemon,
        files.paths,
        windows
      );
    } catch (error) {
      onFailure(`The terminal can't be drawn: ${error instanceof Error ? error.message : String(error)}`);

      return undefined;
    }

    terminals.count += 1;
    terminals.list.push(terminal);
    container.append(terminal.canvas);
    selectTerminal(terminal);

    return terminal;
  };

  const closeTerminal = (terminal: ProgramTerminal) => {
    const list = terminalsRef.current?.list;

    if (list === undefined || list.length === 1) return;

    const index = list.indexOf(terminal);

    list.splice(index, 1);
    terminal.close();
    if (terminal === currentTerminalRef.current) selectTerminal(list[Math.min(index, list.length - 1)]);
    else refresh(undefined);
  };

  useEffect(() => {
    terminalsRef.current = { world: new WorldService(DEFAULT_SEED, daemon), list: [], count: 0 };
    addTerminal();
    void projects.firstRead.then(async () => {
      const terminals = terminalsRef.current;
      const seed = projects.currentProject?.manifest.run.seed ?? DEFAULT_SEED;

      try {
        if (terminals === undefined || terminals.world.seed === seed) return;

        await terminals.world.reset(seed);

        for (const terminal of terminals.list) terminal.reconnect(terminals.world);
      } catch (error) {
        onFailure(`The world of seed "${seed}" can't start: ${error instanceof Error ? error.message : String(error)}`);
      } finally {
        setWorldReady(true);
      }
    });
    breakpointChanges.current = (path, lines) => {
      for (const terminal of terminalsRef.current?.list ?? []) {
        void terminal.session.setBreakpoints(files.paths.resolveUri(path), lines).catch(() => undefined);
      }
    };

    const unsubscribeProjects = projects.subscribe(() => refresh(undefined));
    const unsubscribeFiles = files.subscribe((event) => {
      const list = terminalsRef.current?.list ?? [];

      if (event.kind === 'rename') {
        for (const terminal of list) if (terminal.script === event.oldPath) terminal.script = event.newPath;
      } else if (event.kind === 'files') {
        for (const terminal of list)
          if (terminal.script !== undefined && !files.has(terminal.script)) {
            terminal.script = undefined;
          }
      }
    });

    return () => {
      unsubscribeProjects();
      unsubscribeFiles();
      breakpointChanges.current = undefined;
      for (const terminal of terminalsRef.current?.list ?? []) terminal.close();
      terminalsRef.current?.world.close().catch(() => undefined);
      terminalsRef.current = undefined;
    };
  }, [editor]);

  const run = async (isDebug: boolean) => {
    const terminal = currentTerminalRef.current;
    const world = terminalsRef.current?.world;

    if (terminal === undefined || world === undefined || terminal.state !== 'idle') return;

    const session = terminal.session;

    terminal.profileReport = undefined;
    terminal.setState('running', isDebug ? 'debug' : 'run');
    try {
      const script = terminal.script ?? files.entry;
      const runProject = await projects.read(script, terminal.profile);

      terminal.terminal.setLineLimits(runProject.lineLimits);

      for (const [uri, lines] of editor.getBreakpoints()) await session.setBreakpoints(uri, lines);

      const summary = session.describeExit(
        await session.run({
          documents: files.documents,
          entry: script,
          project: runProject,
          seed: world.seed,
          isDebug,
          isProfileEnabled: terminal.isProfileActive,
          isTerminalExtensionActive: terminal.isTerminalExtensionActive
        })
      );

      if (summary !== undefined) terminal.terminal.printLine(summary);
    } catch (error) {
      if (session === terminal.session) terminal.terminal.printLine(session.describeFailure(error));
    } finally {
      if (session === terminal.session) {
        terminal.terminal.cancelRead();
        terminal.terminal.closeWindow();
        terminal.setState('idle');
      }
    }
  };

  const copyTerminal = async () => {
    if (currentTerminal === undefined) return;
    try {
      await navigator.clipboard.writeText(await currentTerminal.session.renderPlainText(currentTerminal.output));
    } catch (error) {
      onFailure(error instanceof Error ? error.message : String(error));
    }
  };

  const resetWorld = async () => {
    const terminals = terminalsRef.current;

    if (terminals === undefined) return;

    let seed: string;

    try {
      seed = (await projects.read(MANIFEST_PATH)).manifest.run.seed;
    } catch (error) {
      onFailure(error instanceof Error ? error.message : String(error));

      return;
    }

    setWorldReady(false);

    try {
      await terminals.world.reset(seed);
    } catch (error) {
      onFailure(`The world wasn't reset: ${error instanceof Error ? error.message : String(error)}`);

      return;
    } finally {
      setWorldReady(true);
    }

    for (const terminal of terminals.list) {
      if (terminal.state !== 'idle') terminal.terminal.printLine('The program was stopped: the world was reset.');
      terminal.reconnect(terminals.world);
    }

    showStop(currentTerminalRef.current);
  };

  const resume = () => {
    currentTerminal?.setState('running');
  };

  const stop = () => {
    currentTerminal?.terminal.cancelRead();
    currentTerminal?.session.terminate();
  };

  const state = currentTerminal?.state ?? 'idle';
  const isDebugActive = currentTerminal !== undefined && currentTerminal.debug.isActive && state !== 'idle';
  const list = terminalsRef.current?.list ?? [];
  const profiles = Object.keys(projects.currentProject?.manifest.profiles ?? {});
  const isMissingProfile = currentTerminal?.profile !== undefined && !profiles.includes(currentTerminal.profile);

  return (
    <section class="panel execute-panel">
      <header class="panel-header">
        <h2>Execute</h2>
        <button
          type="button"
          class="run"
          disabled={!currentTerminal || state !== 'idle' || !isRuntimeReady || !isWorldReady}
          title={isRuntimeReady ? undefined : WAIT_TITLE}
          onClick={() => void run(false)}
        >
          Run
        </button>
        <button
          type="button"
          class="debug"
          disabled={!currentTerminal || state !== 'idle' || !isRuntimeReady || !isWorldReady}
          title={isRuntimeReady ? undefined : WAIT_TITLE}
          onClick={() => void run(true)}
        >
          Debug
        </button>
        <button
          type="button"
          class="pause"
          disabled={state !== 'running'}
          onClick={() => currentTerminal?.session.pause()}
          title="Stops the program at its next statement, when it runs in debug mode"
        >
          Pause
        </button>
        {!isDebugActive && (
          <button type="button" class="stop" disabled={state === 'idle'} onClick={stop}>
            Stop
          </button>
        )}
        <button type="button" class="clear" onClick={() => currentTerminal?.terminal.clear()}>
          Clear
        </button>
        <button
          type="button"
          class="copy-terminal"
          disabled={!currentTerminal || currentTerminal.output === '' || !wasm.isReady('runtime')}
          title="Copy the terminal's text, without colors and other formatting"
          onClick={() => void copyTerminal()}
        >
          Copy
        </button>
      </header>
      <div class="panel-options">
        <label>
          Script
          <select
            class="script"
            value={currentTerminal?.script ?? ''}
            disabled={!currentTerminal}
            title="The file the terminal's runs start at"
            onChange={(event) => {
              if (currentTerminal === undefined) return;
              currentTerminal.script = event.currentTarget.value === '' ? undefined : event.currentTarget.value;
              refresh(undefined);
            }}
          >
            <option value="">Entry file ({files.entry})</option>
            {files.scripts.map((path) => (
              <option key={path} value={path}>
                {path}
              </option>
            ))}
          </select>
        </label>
        <label>
          Run profile
          <select
            class="profile"
            value={currentTerminal?.profile ?? ''}
            disabled={!currentTerminal}
            title="The greybel.json profile whose run settings the terminal's runs use"
            onChange={(event) => {
              if (currentTerminal === undefined) return;
              currentTerminal.profile = event.currentTarget.value === '' ? undefined : event.currentTarget.value;
              refresh(undefined);
            }}
          >
            <option value="">Default</option>
            {profiles.map((name) => (
              <option key={name} value={name}>
                {name}
              </option>
            ))}
            {isMissingProfile && <option value={currentTerminal.profile}>{currentTerminal.profile} (missing)</option>}
          </select>
        </label>
        <label class="profile-toggle">
          <input
            type="checkbox"
            class="profile-active"
            checked={currentTerminal?.isProfileActive ?? false}
            disabled={!currentTerminal || state !== 'idle'}
            onChange={(event) => {
              if (currentTerminal === undefined) return;
              currentTerminal.isProfileActive = event.currentTarget.checked;
              refresh(undefined);
            }}
          />
          Profile
        </label>
        <label class="terminal-extension-toggle">
          <input
            type="checkbox"
            class="terminal-extension-active"
            checked={currentTerminal?.isTerminalExtensionActive ?? true}
            disabled={!currentTerminal || state !== 'idle'}
            title="Runs with Greybel's terminal extension; unchecked runs with a vanilla Grey Hack terminal, for testing a program's fallback"
            onChange={(event) => {
              if (currentTerminal === undefined) return;
              currentTerminal.isTerminalExtensionActive = event.currentTarget.checked;
              refresh(undefined);
            }}
          />
          Terminal extension
        </label>
        <button
          type="button"
          class="reset-world"
          disabled={!isRuntimeReady || !isWorldReady}
          onClick={() => void resetWorld()}
          title="Generates a new world from run.seed in greybel.json; the programs running in the old one stop"
        >
          New world
        </button>
        <button type="button" class="open-settings" onClick={() => editor.open(MANIFEST_PATH)}>
          greybel.json
        </button>
      </div>
      <div class="terminal-tabs" role="tablist">
        {list.map((terminal) => (
          <div
            key={terminal.name}
            class={`terminal-tab${terminal === currentTerminal ? ' active' : ''}`}
            role="tab"
            aria-selected={terminal === currentTerminal}
            data-state={terminal.state}
            onClick={() => selectTerminal(terminal)}
          >
            <span class="terminal-name">{terminal.name}</span>
            <span class="terminal-script">{terminal.script ?? files.entry}</span>
            {terminal.state !== 'idle' && <span class="terminal-state">{terminal.state}</span>}
            {list.length > 1 && (
              <button
                type="button"
                class="terminal-close"
                title="Closes the terminal, stopping its program"
                onClick={(event) => {
                  event.stopPropagation();
                  closeTerminal(terminal);
                }}
              >
                ×
              </button>
            )}
          </div>
        ))}
        <button
          type="button"
          class="terminal-add"
          title="Opens another terminal, to run a program at the same time as the others"
          onClick={() => addTerminal()}
        >
          +
        </button>
      </div>
      <pre class="terminal-text" aria-live="polite">
        {currentTerminal?.output ?? ''}
      </pre>
      <div class="terminals" ref={containerRef} />
      <ScriptWindowLayerView layer={windows} anchor={containerRef} />
      {currentTerminal?.profileReport !== undefined && (
        <ProfileReportView
          report={currentTerminal.profileReport}
          onOpen={(location) => {
            const path = files.paths.resolvePath(location.uri);

            if (path === undefined) return;
            editor.openAt(path, location.line);
          }}
        />
      )}
      {isDebugActive && <Splitter name="debug" axis="y" side="after" min={120} />}
      {isDebugActive && (
        <DebugPanel key={currentTerminal.name} terminal={currentTerminal} onResume={resume} onStop={stop} />
      )}
    </section>
  );
}
