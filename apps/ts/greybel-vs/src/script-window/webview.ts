import { ApplyGuiOps } from 'greybel-io-web';
import { mount, type WindowAction } from 'greyhack-script-window-web';
import { BinaryReader } from '@typeport/typecast-binary';

import { WebviewChannel } from '../webview/channel';
import { loadPageWasm } from '../webview/wasm';
import type { PageMessage, PanelMessage } from './messages';

const VALUE_EVENTS = ['input', 'keydown', 'pointerup', 'wheel'] as const;
/** A hidden tab gets no animation frames; its window still sends its due events at this interval. */
const HIDDEN_FRAME_MS = 100;

const channel = new WebviewChannel<PageMessage, PanelMessage>();
const host = document.getElementById('window')!;
let lastValuesJson = '';

const scriptWindow = mount(host, {
  wasm: loadPageWasm(),
  requestFrame,
  onEvent: ({ window, id, kind, values }) => {
    channel.post({ type: 'event', event: { window, id, kind, values } });
    reportValues();
  }
});

function requestFrame(frame: () => void): () => void {
  let isDone = false;
  const cancel = (): void => {
    isDone = true;
    cancelAnimationFrame(handle);
    clearTimeout(timer);
  };

  const run = (): void => {
    if (isDone) return;

    cancel();
    frame();
  };

  const handle = requestAnimationFrame(run);
  const timer = setTimeout(run, HIDDEN_FRAME_MS);

  return cancel;
}

function reportValues(): void {
  const values = scriptWindow.getValues();

  if (values === undefined) return;

  const json = JSON.stringify(values);

  if (json === lastValuesJson) return;

  lastValuesJson = json;
  channel.post({ type: 'values', values });
}

async function perform(request: number, action: WindowAction): Promise<void> {
  let refusal: string | null = null;

  try {
    await scriptWindow.ready;
    scriptWindow.perform(action);
  } catch (error) {
    refusal = error instanceof Error ? error.message : String(error);
  }

  reportValues();
  channel.post({ type: 'result', request, refusal });
}

async function readDescription(request: number): Promise<void> {
  await scriptWindow.ready.catch(() => undefined);

  const element = host.querySelector<HTMLElement>('.greyhack-script-window');

  channel.post({
    type: 'description',
    request,
    description: { isShown: element?.style.display === 'block', dump: scriptWindow.getDump() }
  });
}

channel.listen((message) => {
  switch (message.type) {
    case 'apply':
      scriptWindow.apply(ApplyGuiOps.read(new BinaryReader(message.message)));
      void scriptWindow.ready.then(reportValues, () => undefined);
      break;
    case 'perform':
      void perform(message.request, message.action);
      break;
    case 'readDescription':
      void readDescription(message.request);
      break;
  }
});

channel.post({ type: 'ready' });

// `setTimeout` reads values after the window's event handlers.
for (const type of VALUE_EVENTS) host.addEventListener(type, () => setTimeout(reportValues), { capture: true });

scriptWindow.ready.catch((error: unknown) => {
  const message = `Cannot show the script window: ${error instanceof Error ? error.message : String(error)}`;
  const failure = document.createElement('p');

  failure.className = 'render-failure';
  failure.textContent = message;
  host.replaceChildren(failure);
  channel.post({ type: 'failure', message });
});
