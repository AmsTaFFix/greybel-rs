import * as assert from 'assert';
import { ApplyGuiOps, CensorMode, GuiEvent, GuiEventKind, GuiOp, GuiWidget } from 'greybel-io-web';
import { BinaryReader, BinaryWriter } from '@typeport/typecast-binary';

import type { PageMessage, PanelMessage } from '../../src/script-window/messages';
import { ScriptWindowManager } from '../../src/script-window/manager';
import { type FakeWebviewPanel, Uri, ViewColumn, window } from './support/vscode';

class FakeMemento {
  readonly #values = new Map<string, unknown>();

  get<T>(key: string): T | undefined {
    return this.#values.get(key) as T | undefined;
  }

  update(key: string, value: unknown): Promise<void> {
    this.#values.set(key, value);

    return Promise.resolve();
  }
}

const CREATE = new GuiOp.CreateWindow({ window: 3, title: 'Login', program: '/bin/login', width: 300, height: 200 });
const NAME = new GuiOp.AddWidget({ window: 3, id: 'name', widget: GuiWidget.Input, value: 'bob' });
const SHOW = new GuiOp.ShowWindow({ window: 3 });
const CLOSE = new GuiOp.CloseWindow({ window: 3 });

function createBatch(...ops: GuiOp[]): { ops: GuiOp[]; censor: CensorMode[] } {
  return { ops, censor: [] };
}

function readFlushes(panel: FakeWebviewPanel): number[][][] {
  return (panel.webview.messages as PanelMessage[])
    .filter((message) => message.type === 'apply')
    .map((message) => encode(ApplyGuiOps.read(new BinaryReader(message.message)).ops));
}

function encode(ops: GuiOp[]): number[][] {
  return ops.map((op) => {
    const writer = new BinaryWriter();

    op.write(writer);

    return [...writer.getBytes()];
  });
}

function receive(panel: FakeWebviewPanel, message: PageMessage): void {
  panel.webview.receive(message);
}

describe('ScriptWindowManager', function () {
  let state: FakeMemento;
  let preview: { viewColumn: ViewColumn | undefined };
  let windows: ScriptWindowManager;
  let events: GuiEvent.Fields[];

  beforeEach(function () {
    window.panels.length = 0;
    state = new FakeMemento();
    preview = { viewColumn: undefined };
    windows = new ScriptWindowManager(new Uri('/extension') as never, state as never, preview);
    events = [];
  });

  afterEach(function () {
    windows.dispose();
  });

  function startRun() {
    return windows.createRun((event) => events.push(event));
  }

  it("should open a panel on the window's first show, titled as the window, with the ops before it", function () {
    const run = startRun();

    run.apply(createBatch(CREATE, NAME));

    assert.strictEqual(window.panels.length, 0);

    run.apply(createBatch(SHOW));

    const [panel] = window.panels;

    receive(panel!, { type: 'ready' });

    assert.strictEqual(window.panels.length, 1);
    assert.strictEqual(panel!.title, 'Login');
    assert.deepStrictEqual(panel!.showOptions, { viewColumn: ViewColumn.Beside, preserveFocus: false });
    assert.deepStrictEqual(readFlushes(panel!), [encode([CREATE, NAME]), encode([SHOW])]);
    assert.ok(panel!.webview.html.includes("'wasm-unsafe-eval'"));

    run.apply(createBatch(new GuiOp.SetWidget({ window: 3, id: 'name', value: 'eve' }), SHOW));

    assert.strictEqual(window.panels.length, 1);
    assert.strictEqual(readFlushes(panel!).length, 3);
  });

  it('should give the page the censor of each flush', function () {
    const run = startRun();

    run.apply({ ops: [CREATE, SHOW], censor: [CensorMode.Ip] });
    receive(window.panels[0]!, { type: 'ready' });

    const [message] = window.panels[0]!.webview.messages as PanelMessage[];

    assert.ok(message?.type === 'apply');
    assert.deepStrictEqual(ApplyGuiOps.read(new BinaryReader(message.message)).censor, [CensorMode.Ip]);
  });

  it("should ignore the ops of another window than the run's open one", function () {
    const run = startRun();

    run.apply(createBatch(new GuiOp.ShowWindow({ window: 9 })));
    run.apply(createBatch(CREATE, new GuiOp.ShowWindow({ window: 2 })));

    assert.strictEqual(window.panels.length, 0);
  });

  it('should open where the preview is, and where the program was last', function () {
    preview.viewColumn = ViewColumn.Three;

    const run = startRun();

    run.apply(createBatch(CREATE, SHOW));

    const [first] = window.panels;

    assert.deepStrictEqual(first!.showOptions, { viewColumn: ViewColumn.Three, preserveFocus: false });

    first!.move(ViewColumn.One);
    run.apply(createBatch(CLOSE));
    run.apply(createBatch(CREATE, SHOW));

    assert.deepStrictEqual(window.panels[1]!.showOptions, { viewColumn: ViewColumn.One, preserveFocus: false });
  });

  it("should remember the columns of the game's 50 newest programs", function () {
    const run = startRun();

    for (let index = 0; index <= ScriptWindowManager.MAX_PLACEMENTS; index++) {
      run.apply(
        createBatch(
          new GuiOp.CreateWindow({ window: index, title: 'T', program: `p${index}`, width: 1, height: 1 }),
          new GuiOp.ShowWindow({ window: index })
        )
      );
      window.panels.at(-1)!.move(ViewColumn.Three);
      run.apply(createBatch(new GuiOp.CloseWindow({ window: index })));
    }

    const columns = state.get<[string, ViewColumn][]>(ScriptWindowManager.COLUMNS_KEY)!;

    assert.strictEqual(columns.length, ScriptWindowManager.MAX_PLACEMENTS);
    assert.deepStrictEqual(columns[0], ['p1', ViewColumn.Three]);
    assert.deepStrictEqual(columns.at(-1), [`p${ScriptWindowManager.MAX_PLACEMENTS}`, ViewColumn.Three]);
  });

  it("should dispose the panel on a CloseWindow op without an event, and open the next window's", function () {
    const run = startRun();

    run.apply(createBatch(CREATE, SHOW));
    run.apply(createBatch(CLOSE));

    assert.ok(window.panels[0]!.isDisposed);
    assert.deepStrictEqual(events, []);
    assert.deepStrictEqual(windows.panels, []);

    run.apply(createBatch(new GuiOp.CreateWindow({ window: 4, title: 'B', program: 'b', width: 1, height: 1 })));
    run.apply(createBatch(new GuiOp.ShowWindow({ window: 4 })));

    assert.strictEqual(window.panels.length, 2);
    assert.strictEqual(window.panels[1]!.title, 'B');
  });

  it('should not open a window that closed before it showed', function () {
    startRun().apply(createBatch(CREATE, SHOW, CLOSE));

    assert.strictEqual(window.panels.length, 0);
  });

  it("should send the page's events, and close a window whose title-bar close the page sent", function () {
    const run = startRun();

    run.apply(createBatch(CREATE, SHOW));

    const [panel] = window.panels;
    const click = { window: 3, id: 'ok', kind: GuiEventKind.Click, values: { name: 'bob' } };
    const close = { window: 3, kind: GuiEventKind.Close, values: { name: 'bob' } };

    receive(panel!, { type: 'event', event: click });
    receive(panel!, { type: 'event', event: close });

    assert.deepStrictEqual(events, [click, close]);
    assert.ok(panel!.isDisposed);

    run.apply(createBatch(CLOSE));

    assert.deepStrictEqual(events, [click, close]);
  });

  it("should send close with the window's last values at once when the tab closes", function () {
    const run = startRun();

    run.apply(createBatch(CREATE, NAME, SHOW));

    const [panel] = window.panels;

    receive(panel!, { type: 'values', values: { name: 'bob!' } });
    panel!.dispose();

    assert.deepStrictEqual(events, [{ window: 3, kind: GuiEventKind.Close, values: { name: 'bob!' } }]);

    // After a tab close, later ops with the same id belong to another window.
    run.apply(createBatch(new GuiOp.SetWidget({ window: 3, id: 'name', value: 'x' }), SHOW));

    assert.strictEqual(window.panels.length, 1);
  });

  it("should dispose the run's panels at its end without events, and ignore later ops", function () {
    const run = startRun();
    const other = startRun();

    run.apply(createBatch(CREATE, SHOW));
    other.apply(createBatch(CREATE, SHOW));
    run.end();

    assert.ok(window.panels[0]!.isDisposed);
    assert.ok(!window.panels[1]!.isDisposed);
    assert.deepStrictEqual(events, []);

    run.apply(createBatch(CREATE, SHOW));

    assert.strictEqual(window.panels.length, 2);
  });

  it('should send the page its ops and requests once the page is ready, and return its responses', async function () {
    const run = startRun();

    run.apply(createBatch(CREATE, SHOW));

    const [scriptWindow] = windows.panels;
    const [panel] = window.panels;
    const description = scriptWindow!.readDescription();
    const action = scriptWindow!.perform({ click: { id: 'name' } });

    assert.deepStrictEqual(panel!.webview.messages, []);

    receive(panel!, { type: 'ready' });

    const requests = (panel!.webview.messages as PanelMessage[]).filter((message) => message.type !== 'apply');

    assert.deepStrictEqual(readFlushes(panel!), [encode([CREATE, SHOW])]);
    assert.deepStrictEqual(
      (panel!.webview.messages as PanelMessage[]).map((message) => message.type),
      ['apply', 'readDescription', 'perform']
    );

    for (const message of requests) {
      if (message.type === 'readDescription') {
        receive(panel!, { type: 'description', request: message.request, description: { isShown: true, dump: 'd' } });
      } else if (message.type === 'perform') {
        receive(panel!, { type: 'result', request: message.request, refusal: "can't be clicked" });
      }
    }

    assert.deepStrictEqual(await description, { isShown: true, dump: 'd' });
    assert.strictEqual(await action, "can't be clicked");
  });
});
