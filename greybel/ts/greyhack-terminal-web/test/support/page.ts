const PIXEL_LIMIT = 8;

import { ClientWorkerDriver } from '@typeport/duplex-client-driver-worker';
import { Output } from 'greybel-io-web';
import { OutputBatch, ProgramChannel, ShowScreen } from 'greybel-io-web/program';

import type { Image, LineLimits, Scene, TerminalPage } from '../../src/index.js';

export interface Difference {
  readonly mean: number;
  readonly max: number;
  readonly overLimit: number;
}

let activeConnection: { readonly terminal: TerminalPage; readonly program: ProgramChannel } | undefined;

let nextDraw: Promise<unknown> | undefined;

function awaitFrame(): Promise<void> {
  return new Promise((resolve) => requestAnimationFrame(() => resolve()));
}

function getConnection(): NonNullable<typeof activeConnection> {
  if (activeConnection === undefined) throw new Error('the terminal is not open');

  return activeConnection;
}

let lastScene: Scene | undefined;
let lastFrame: Scene | Image | undefined;

function showsText(frame: Scene | Image): boolean {
  if ('meshes' in frame) return frame.meshes.length > 0;

  const { rgba } = frame;

  for (let index = 4; index < rgba.length; index += 4) {
    if (rgba[index] !== rgba[0] || rgba[index + 1] !== rgba[1] || rgba[index + 2] !== rgba[2]) return true;
  }

  return false;
}

async function awaitTextDraw(): Promise<Scene | Image> {
  for (;;) {
    const frame = await getConnection().terminal.awaitDraw();

    if (showsText(frame)) return frame;
  }
}

export function getVertexBytes(): number {
  return lastScene?.meshes.reduce((sum, mesh) => sum + mesh.vertices.length, 0) ?? 0;
}

export function getPlacementDescription(): Record<string, number | number[]> | undefined {
  const placement = lastFrame?.placements[0];

  if (placement === undefined) return undefined;

  return {
    id: placement.id,
    version: Number(placement.version),
    x: placement.x,
    y: placement.y,
    width: placement.width,
    height: placement.height,
    scale: placement.scale,
    rgba: Array.from(placement.rgba)
  };
}

export function getRegionDescription(): Record<string, number> | undefined {
  const region = lastFrame?.region;

  if (region === undefined || region === null) return undefined;

  return {
    y: region.y,
    width: region.width,
    height: region.height,
    textY: region.textY,
    textHeight: region.textHeight
  };
}

export function readPixel(x: number, y: number): number[] {
  const canvas = document.getElementById('terminal') as HTMLCanvasElement;
  const gl = canvas.getContext('webgl2');

  if (gl !== null) {
    const pixel = new Uint8Array(4);

    gl.readPixels(x, canvas.height - y - 1, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixel);

    return Array.from(pixel);
  }

  const context = canvas.getContext('2d')!;

  return Array.from(context.getImageData(x, y, 1, 1).data);
}

export function expectDraw(): void {
  nextDraw = getConnection().terminal.awaitDraw();
}

export async function awaitDraw(): Promise<void> {
  await nextDraw;
  await awaitFrame();
}

export async function open(wasm: string): Promise<void> {
  const { port1, port2 } = new MessageChannel();
  const bytes = Uint8Array.from(atob(wasm), (character) => character.charCodeAt(0));

  const page = greyhackTerminalWeb.openTerminal(document.getElementById('terminal') as HTMLCanvasElement, port1, bytes);
  const recordDraws = (): void => {
    void page.awaitDraw().then((frame) => {
      lastFrame = frame;
      if ('meshes' in frame) lastScene = frame;
      recordDraws();
    });
  };

  recordDraws();

  const program = ClientWorkerDriver.adopt(port2);
  const channel = new ProgramChannel(program.transport);

  program.start();
  await new Promise<void>((resolve) => channel.subscribeAck(() => resolve()));
  activeConnection = { terminal: page, program: channel };
}

export async function redraw(): Promise<void> {
  await getConnection().terminal.redraw();
  await awaitFrame();
}

export async function print(text: string): Promise<void> {
  const textDraw = awaitTextDraw();

  await getConnection().program.send(
    new OutputBatch({ entries: [new Output.Print({ text, newLine: false, replace: false })] })
  );
  await textDraw;
  await awaitFrame();
}

export async function drawOutput(text: string): Promise<void> {
  const draw = getConnection().terminal.awaitDraw();

  await getConnection().program.send(
    new OutputBatch({ entries: [new Output.Print({ text, newLine: false, replace: false })] })
  );
  await draw;
  await awaitFrame();
}

async function decodePixels(image: string): Promise<Uint8ClampedArray> {
  const imageElement = document.createElement('img');

  imageElement.src = `data:image/png;base64,${image}`;
  await imageElement.decode();

  const context = new OffscreenCanvas(imageElement.width, imageElement.height).getContext('2d')!;

  context.drawImage(imageElement, 0, 0);

  return context.getImageData(0, 0, imageElement.width, imageElement.height).data;
}

export async function readScreenshotPixel(image: string, x: number, y: number): Promise<number[]> {
  const imageElement = document.createElement('img');

  imageElement.src = `data:image/png;base64,${image}`;
  await imageElement.decode();

  const context = new OffscreenCanvas(imageElement.width, imageElement.height).getContext('2d')!;

  context.drawImage(imageElement, 0, 0);

  return Array.from(context.getImageData(x, y, 1, 1).data);
}

export async function readTextRows(image: string): Promise<number[]> {
  const imageElement = document.createElement('img');

  imageElement.src = `data:image/png;base64,${image}`;
  await imageElement.decode();

  const context = new OffscreenCanvas(imageElement.width, imageElement.height).getContext('2d')!;

  context.drawImage(imageElement, 0, 0);

  const { data } = context.getImageData(0, 0, imageElement.width, imageElement.height);
  const rows = new Set<number>();

  for (let index = 0; index < data.length; index += 4) {
    if (data[index] !== 255 || data[index + 1] !== 255 || data[index + 2] !== 255) continue;
    rows.add(Math.floor(index / 4 / imageElement.width));
  }

  return [...rows].sort((a, b) => a - b);
}

export async function showScreen(texts: string[]): Promise<void> {
  const draw = getConnection().terminal.awaitDraw();

  await getConnection().program.send(
    new ShowScreen({ entries: texts.map((text) => new Output.Print({ text, newLine: true, replace: false })) })
  );
  await draw;
  await awaitFrame();
}

const regionCollapseEvents: boolean[] = [];

export function setTerminalSize(size: { width: number; height: number } | undefined): void {
  getConnection().terminal.setTerminalSize(size);
}

export function setRegionCollapse(isCollapsed: boolean): void {
  getConnection().terminal.setRegionCollapse(isCollapsed);
}

export function observeRegionCollapse(): void {
  getConnection().terminal.addRegionCollapseListener((isCollapsed) => regionCollapseEvents.push(isCollapsed));
}

export function getRegionCollapseEvents(): boolean[] {
  return regionCollapseEvents;
}

export function setLineLimits(limits: LineLimits.Fields | undefined): void {
  getConnection().terminal.setLineLimits(limits);
}

export async function compare(shot: string, capture: string): Promise<Difference> {
  const [shotPixels, capturePixels] = await Promise.all([decodePixels(shot), decodePixels(capture)]);
  let sum = 0;
  let max = 0;
  let overLimit = 0;

  for (let index = 0; index < shotPixels.length; index += 4) {
    let pixel = 0;

    for (let channel = 0; channel < 3; channel++) {
      const difference = Math.abs(shotPixels[index + channel]! - capturePixels[index + channel]!);

      sum += difference;
      pixel = Math.max(pixel, difference);
    }

    max = Math.max(max, pixel);
    if (!(pixel > PIXEL_LIMIT)) continue;
    overLimit++;
  }

  const count = shotPixels.length / 4;

  return { mean: sum / (count * 3), max, overLimit: overLimit / count };
}
