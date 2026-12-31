import { LOGO, REPOSITORY } from 'greybel-endpoints';
import { useEffect, useMemo, useReducer, useRef, useState } from 'preact/hooks';

import { Builder } from '../builder.js';
import { LanguageServer } from '../editor/language-server.js';
import { ProjectEditor } from '../editor/view.js';
import { ProjectFileManager } from '../project-file-manager.js';
import type { LocalFolder } from '../files/local-folder.js';
import type { ProjectContent } from '../project/content.js';
import { ProjectReader } from '../project/reader.js';
import { useServices } from './services.js';
import { ExecutePanel } from './execute-panel.js';
import { FolderControls } from './folder-controls.js';
import { FileList } from './file-list.js';
import { WasmStatus } from './wasm-status.js';
import { TabBar } from './tab-bar.js';
import { ReferencePanel } from './reference-panel.js';
import { Splitter } from './splitter.js';
import { TransformPanel } from './transform-panel.js';

const NOTICE_TIME = 10_000;

const HINT =
  'This environment is a simulation and may not fully replicate every detail of the real in-game environment. ' +
  'To access the root account, use the username root with the password test.';

interface Notice {
  readonly id: number;
  readonly text: string;
}

export interface AppConfiguration {
  readonly content: ProjectContent;
  readonly folder: LocalFolder | undefined;
  readonly onOpen: (content: ProjectContent, folder: LocalFolder | undefined) => void;
  readonly onClear: () => void;
}

export function App({ content, folder, onOpen, onClear }: AppConfiguration) {
  const editorRef = useRef<HTMLDivElement>(null);
  const breakpointChanges = useRef<((path: string, lines: number[]) => void) | undefined>(undefined);
  const services = useServices();
  const { storage } = services;
  const files = useMemo(() => new ProjectFileManager(content, services.paths), []);
  const [editor, setEditor] = useState<ProjectEditor>();
  const [projects, setProjects] = useState<ProjectReader>();
  const [, refresh] = useReducer((count: number) => count + 1, 0);
  const [notices, setNotices] = useState<readonly Notice[]>([]);
  const [link, setLink] = useState<string>();
  const [isReferenceOpen, setReferenceOpen] = useState(false);
  const [hasSaveRequest, setSaveRequest] = useState(false);
  const builder = useMemo(() => new Builder(services.daemon), []);

  const notify = (text: string) => {
    const id = Date.now() + Math.random();

    setNotices((current) => [...current, { id, text }]);
    setTimeout(() => setNotices((current) => current.filter((notice) => notice.id !== id)), NOTICE_TIME);
  };

  useEffect(() => {
    const parent = editorRef.current;

    if (parent === null) return;

    const server = new LanguageServer(files, services.wasm, services.highlighter);
    const projectEditor = new ProjectEditor(parent, {
      files,
      client: server.client,
      manifestLanguageSupport: services.manifestLanguageSupport,
      onBreakpointsChange: (path, lines) => breakpointChanges.current?.(path, lines),
      onTabsChange: () => refresh(undefined)
    });

    server.workspace.attach(projectEditor);

    const projectReader = new ProjectReader(server.client, files);
    const unsubscribeProjects = projectReader.subscribe(() => projectEditor.showProblem(projectReader.problem));
    const unsubscribe = files.subscribe((event) => {
      storage.store(files.content);
      if (event.kind === 'edit') return;
      refresh(undefined);
    });

    setEditor(projectEditor);
    setProjects(projectReader);

    return () => {
      unsubscribe();
      unsubscribeProjects();
      projectReader.close();
      projectEditor.destroy();
      server.close();
      builder.close();
    };
  }, []);

  const save = async () => {
    setSaveRequest(true);
    try {
      setLink(await storage.save(files.content));
    } catch (error) {
      notify(error instanceof Error ? error.message : String(error));
    } finally {
      setSaveRequest(false);
    }
  };

  const clearWorkspace = () => {
    if (!confirm('Clear the workspace and remove its share link? Files on disk are not changed.')) return;
    onClear();
  };

  return (
    <div class="editor-app">
      <header class="toolbar">
        <h1>
          <img class="logo" src={LOGO} alt="" />
          <span class="title-text">Greybel Editor</span>
        </h1>
        <button
          type="button"
          class="share"
          title="Share"
          aria-label="Share"
          onClick={() => setLink(storage.createShareLink(files.content))}
        >
          <span class="codicon codicon-share" aria-hidden="true" />
        </button>
        <FolderControls files={files} editor={editor} folder={folder} onOpen={onOpen} onNotice={notify} />
        {storage.canSave && (
          <button
            type="button"
            class="save"
            disabled={hasSaveRequest}
            title="Save"
            aria-label="Save"
            onClick={() => void save()}
          >
            <span class="codicon codicon-save" aria-hidden="true" />
          </button>
        )}
        <button
          type="button"
          class="reference-toggle"
          title="API reference"
          aria-label="API reference"
          aria-pressed={isReferenceOpen}
          onClick={() => setReferenceOpen(!isReferenceOpen)}
        >
          <span class="codicon codicon-book" aria-hidden="true" />
        </button>
        <button
          type="button"
          class="clear-workspace"
          title="Clear workspace"
          aria-label="Clear workspace"
          onClick={clearWorkspace}
        >
          <span class="codicon codicon-trash" aria-hidden="true" />
        </button>
        <WasmStatus />
        <span class="hint">{HINT}</span>
        <a
          class="star-link"
          href={REPOSITORY}
          target="_blank"
          rel="noopener noreferrer"
          title="Star on GitHub"
          aria-label="Star on GitHub"
        >
          <span class="codicon codicon-star-full" aria-hidden="true" />
        </a>
      </header>
      {link !== undefined && (
        <div class="link-popup" role="dialog">
          <textarea readOnly value={link} onFocus={(event) => event.currentTarget.select()} />
          <button type="button" onClick={() => void navigator.clipboard.writeText(link)}>
            Copy
          </button>
          <button type="button" onClick={() => setLink(undefined)}>
            Close
          </button>
        </div>
      )}
      <main class="workspace">
        {editor && <FileList files={files} editor={editor} path={editor.path} onFailure={notify} />}
        {editor && <Splitter name="file-list" axis="x" side="before" min={120} />}
        <div class="code-area">
          {editor && <TabBar editor={editor} />}
          <div class="code" ref={editorRef} hidden={editor !== undefined && editor.path === undefined} />
          {editor && editor.path === undefined && <p class="no-file">Open a file of the list to edit it.</p>}
        </div>
        {isReferenceOpen && editor && <Splitter name="reference" axis="x" side="after" min={200} />}
        {isReferenceOpen && editor && <ReferencePanel editor={editor} />}
      </main>
      {editor && projects && <Splitter name="panels" axis="y" side="after" min={120} />}
      {editor && projects && (
        <div class="panels">
          <TransformPanel builder={builder} editor={editor} files={files} projects={projects} onFailure={notify} />
          <Splitter name="transform" axis="x" side="before" min={200} />
          <ExecutePanel
            editor={editor}
            files={files}
            projects={projects}
            breakpointChanges={breakpointChanges}
            onFailure={notify}
          />
        </div>
      )}
      <ul class="notices">
        {notices.map((notice) => (
          <li
            key={notice.id}
            onClick={() => setNotices((current) => current.filter((otherNotice) => otherNotice.id !== notice.id))}
          >
            {notice.text}
          </li>
        ))}
      </ul>
    </div>
  );
}
