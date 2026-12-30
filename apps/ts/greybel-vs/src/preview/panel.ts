import vscode, { Uri } from 'vscode';
import { ClientWorkerDriver } from '@typeport/duplex-client-driver-worker';
import { providerWorkerAttachment } from '@typeport/duplex-provider-driver-worker';
import type { Output } from 'greybel-io-web';
import { OutputBatch, ProgramChannel, ShowScreen } from 'greybel-io-web/program';
import type { TerminalLineLimits } from 'greybel-project';
import type { TerminalArea } from 'greybel-runtime';

import { Feature } from '../feature';
import type { JobList } from '../jobs/job-list';
import {
  EditorChannel,
  EditorRouter,
  LineLimits,
  ReadFrame,
  SetRegionCollapse,
  SetLineLimits,
  SetTerminalSize,
  ShowSources,
  Source,
  TerminalSize,
  type CollapseRegion,
  type FrameDescription,
  type ResizeTerminal,
  type SelectSource
} from './preview.provider.generated';
import { createPreviewPage } from './page';
import { type PreviewSource, PreviewSourceList, type SourceListObserver } from './source-list';
import { WebviewTarget } from '../webview/target';

export class Preview extends Feature implements SourceListObserver {
  static readonly TERMINAL_SIZE_TIMEOUT_MS = 2000;
  static readonly STORE_DELAY_MS = 3000;

  readonly #extensionUri: Uri;
  readonly #jobs: JobList;
  readonly #sources: PreviewSourceList;
  #panel: vscode.WebviewPanel | null = null;
  #channel: ProgramChannel | null = null;
  #page: EditorChannel | null = null;
  #visibleSource: PreviewSource | null = null;
  #terminalSize: TerminalArea.Fields | undefined;
  #isRegionCollapsed = false;
  readonly #storeTimers = new Map<PreviewSource, ReturnType<typeof setTimeout>>();
  readonly #resizeEmitter = new vscode.EventEmitter<TerminalArea.Fields>();
  readonly onDidResizeTerminal = this.#resizeEmitter.event;

  constructor(extensionUri: Uri, jobs: JobList) {
    super();
    this.#extensionUri = extensionUri;
    this.#jobs = jobs;
    this.#sources = new PreviewSourceList(
      this,
      Math.max(0, ...jobs.records.map((record) => record.outputSource ?? 0)) + 1
    );
    this.register(
      vscode.commands.registerCommand('greybel.preview', (sourceId?: number) => this.open(sourceId)),
      { dispose: () => this.#panel?.dispose() },
      { dispose: () => this.#storeNow() },
      this.#resizeEmitter
    );
  }

  open(sourceId?: number): void {
    if (sourceId !== undefined && this.#sources.currentSource?.id !== sourceId && !this.#sources.select(sourceId)) {
      const job = this.#jobs.records.find((record) => record.outputSource === sourceId);

      if (job?.output !== undefined) this.#sources.restore(sourceId, job.output);
    }

    if (this.#panel) {
      this.#panel.reveal(vscode.ViewColumn.Beside, true);

      return;
    }

    const panel = vscode.window.createWebviewPanel(
      'greyHackOutputPreview',
      'Grey Hack Output Preview',
      {
        viewColumn: vscode.ViewColumn.Beside,
        preserveFocus: true
      },
      {
        enableScripts: true,
        localResourceRoots: [this.#extensionUri],
        retainContextWhenHidden: true
      }
    );

    panel.webview.html = createPreviewPage(panel.webview, this.#extensionUri);

    const page = ClientWorkerDriver.adopt(new WebviewTarget(panel.webview), {
      additionalAttachments: [providerWorkerAttachment]
    });
    const channel = new ProgramChannel(page.transport);
    const pageChannel = new EditorChannel(page.transport, { routers: [new PageRequestRouter(this)] });

    page.start();
    this.#panel = panel;
    this.#channel = channel;
    this.#page = pageChannel;
    void pageChannel.send(new SetRegionCollapse({ isCollapsed: this.#isRegionCollapsed }));
    this.#showCurrentSource();

    panel.onDidDispose(() => {
      pageChannel.close();
      channel.close();
      page.dispose();
      this.#panel = null;
      this.#channel = null;
      this.#page = null;
      this.#terminalSize = undefined;
    });
  }

  get viewColumn(): vscode.ViewColumn | undefined {
    return this.#panel?.viewColumn;
  }

  get sources(): readonly PreviewSource[] {
    return this.#sources.sources;
  }

  getTerminalSize(): TerminalArea.Fields | undefined {
    return this.#terminalSize;
  }

  async awaitTerminalSize(): Promise<TerminalArea.Fields | undefined> {
    if (this.#terminalSize !== undefined || this.#panel === null) return this.#terminalSize;

    return new Promise((resolve) => {
      const timer = setTimeout(() => {
        listener.dispose();
        resolve(this.#terminalSize);
      }, Preview.TERMINAL_SIZE_TIMEOUT_MS);
      const listener = this.onDidResizeTerminal((size) => {
        clearTimeout(timer);
        listener.dispose();
        resolve(size);
      });
    });
  }

  /** Also draws the page's current screen. */
  async readFrame(): Promise<FrameDescription> {
    if (this.#page === null) throw new Error('the preview is not open');

    return this.#page.send(new ReadFrame());
  }

  resizeTerminal(size: TerminalArea.Fields): void {
    this.#terminalSize = size;
    this.#resizeEmitter.fire(size);
  }

  setRegionCollapse(isCollapsed: boolean): void {
    this.#isRegionCollapsed = isCollapsed;
  }

  selectSource(id: number): void {
    this.#sources.select(id);
  }

  createSource(name: string, lineLimits: TerminalLineLimits | undefined): PreviewSource {
    return this.#sources.create(name, lineLimits);
  }

  handleEntries(source: PreviewSource, entries: Output[]): void {
    this.#scheduleStore(source);
    if (source !== this.#visibleSource) return;
    this.#channel?.send(new OutputBatch({ entries }));
  }

  handleTerminalSize(source: PreviewSource): void {
    if (source !== this.#visibleSource) return;
    this.#sendTerminalSize(source);
  }

  handleChange(): void {
    if (this.#sources.currentSource !== this.#visibleSource) this.#showCurrentSource();
    else this.#showSources();
  }

  #sendTerminalSize(source: PreviewSource | null): void {
    const size = source?.terminalSize;

    void this.#page?.send(new SetTerminalSize({ size: size === undefined ? undefined : new TerminalSize(size) }));
  }

  #scheduleStore(source: PreviewSource): void {
    if (this.#storeTimers.has(source)) return;

    const timer = setTimeout(() => {
      this.#storeTimers.delete(source);
      void source.readScreen().then(() => this.#jobs.storeOutput(source.id, source.store()));
    }, Preview.STORE_DELAY_MS);

    this.#storeTimers.set(source, timer);
  }

  #storeNow(): void {
    for (const [source, timer] of this.#storeTimers) {
      clearTimeout(timer);
      this.#jobs.storeOutput(source.id, source.store());
    }

    this.#storeTimers.clear();
  }

  #showCurrentSource(): void {
    const source = this.#sources.currentSource;

    this.#visibleSource = source;

    const limits = source?.lineLimits;

    void this.#page?.send(new SetLineLimits({ limits: limits === undefined ? undefined : new LineLimits(limits) }));
    this.#showSources();
    this.#sendTerminalSize(source);
    this.#channel?.send(new ShowScreen({ entries: source?.state ?? [] }));
    if (source === null || source.entries.length === 0) return;
    this.#channel?.send(new OutputBatch({ entries: source.entries }));
  }

  #showSources(): void {
    const sources = this.#sources.sources.map(
      (source) => new Source({ id: source.id, label: source.label, isActive: source.isActive })
    );

    void this.#page?.send(new ShowSources({ sources, currentSource: this.#sources.currentSource?.id }));
  }
}

class PageRequestRouter extends EditorRouter {
  readonly #preview: Preview;

  constructor(preview: Preview) {
    super();
    this.#preview = preview;
  }

  override handleResizeTerminal(message: ResizeTerminal): void {
    this.#preview.resizeTerminal({ width: message.width, height: message.height });
  }

  override handleSelectSource(message: SelectSource): void {
    this.#preview.selectSource(message.id);
  }

  override handleCollapseRegion(message: CollapseRegion): void {
    this.#preview.setRegionCollapse(message.isCollapsed);
  }
}
