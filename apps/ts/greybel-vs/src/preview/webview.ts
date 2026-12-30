import '@vscode/codicons/dist/codicon.css';
import { ClientWorkerDriver } from '@typeport/duplex-client-driver-worker';
import { providerWorkerAttachment } from '@typeport/duplex-provider-driver-worker';
import { openTerminal, type Image, type Scene } from 'greyhack-terminal-web';

import { ExtensionTarget } from '../webview/extension-target';
import { getVsCodeApi } from '../webview/vscode-api';
import { loadPageWasm } from '../webview/wasm';
import {
  ScenePlacement,
  Region,
  CollapseRegion,
  FrameDescription,
  PageChannel,
  PageRouter,
  ResizeTerminal,
  SelectSource,
  type SetRegionCollapse,
  type SetLineLimits,
  type SetTerminalSize,
  type ShowSources,
  type Source
} from './preview.client.generated';

const canvas = document.getElementById('terminal') as HTMLCanvasElement;
const titleText = document.getElementById('window-title-text')!;
const sourcePicker = document.getElementById('source-picker')!;
const sourceSelect = document.getElementById('window-source') as HTMLSelectElement;
const extension = ClientWorkerDriver.adopt(new ExtensionTarget(getVsCodeApi()), {
  additionalAttachments: [providerWorkerAttachment]
});

let page: ReturnType<typeof openTerminal> | undefined;
let shownText = '';

function describeSource(source: Source | undefined, isListEntry: boolean): string {
  if (source === undefined) return 'Terminal';

  return `Terminal (${source.label})${isListEntry && !source.isActive ? ' · ended' : ''}`;
}

function describeFrame(frame: Scene | Image | undefined): FrameDescription {
  const region = frame?.region;

  return new FrameDescription({
    placements: (frame?.placements ?? []).map(
      (placement) =>
        new ScenePlacement({
          id: placement.id,
          version: placement.version,
          x: placement.x,
          y: placement.y,
          width: placement.width,
          height: placement.height,
          scale: placement.scale,
          rgba: placement.rgba
        })
    ),
    region:
      region === undefined
        ? undefined
        : new Region({
            x: region.x,
            y: region.y,
            width: region.width,
            height: region.height,
            textY: region.textY,
            textHeight: region.textHeight
          }),
    meshCount: frame !== undefined && 'meshes' in frame ? frame.meshes.length : 0,
    text: shownText
  });
}

class EditorRequestRouter extends PageRouter {
  override handleShowSources(message: ShowSources): void {
    const { sources, currentSource } = message;

    titleText.textContent = describeSource(
      sources.find((source) => source.id === currentSource),
      false
    );
    sourcePicker.classList.toggle('has-choices', sources.length > 1);
    sourceSelect.replaceChildren(
      ...sources.map(
        (source) => new Option(describeSource(source, true), String(source.id), false, source.id === currentSource)
      )
    );
  }

  override handleSetLineLimits(message: SetLineLimits): void {
    const { limits } = message;

    page?.setLineLimits(
      limits === undefined ? undefined : { textPerLine: limits.textPerLine, tagsPerLine: limits.tagsPerLine }
    );
  }

  override handleSetRegionCollapse(message: SetRegionCollapse): void {
    page?.setRegionCollapse(message.isCollapsed);
  }

  override handleSetTerminalSize(message: SetTerminalSize): void {
    const { size } = message;

    page?.setTerminalSize(size === undefined ? undefined : { width: size.width, height: size.height });
  }

  override async handleReadFrame(): Promise<FrameDescription> {
    return describeFrame(await page?.redraw());
  }
}

const editor = new PageChannel(extension.transport, { routers: [new EditorRequestRouter()] });

sourceSelect.addEventListener('change', () => void editor.send(new SelectSource({ id: Number(sourceSelect.value) })));

function reportTerminalSize(): void {
  if (canvas.clientWidth === 0 || canvas.clientHeight === 0) return;
  void editor.send(new ResizeTerminal({ width: canvas.clientWidth, height: canvas.clientHeight }));
}

new ResizeObserver(reportTerminalSize).observe(canvas);

try {
  page = openTerminal(canvas, extension.transport, loadPageWasm());
  page.addTextListener((text) => (shownText = text));
  page.addRegionCollapseListener((isCollapsed) => void editor.send(new CollapseRegion({ isCollapsed })));
} catch (error) {
  const failureElement = document.createElement('p');

  failureElement.className = 'render-failure';
  failureElement.textContent = `Cannot render the terminal preview: ${error instanceof Error ? error.message : String(error)}`;
  canvas.replaceWith(failureElement);
}

extension.start();
