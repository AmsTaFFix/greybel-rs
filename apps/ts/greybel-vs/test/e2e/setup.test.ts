import * as assert from 'assert';
import { existsSync, readFileSync } from 'fs';
import * as vscode from 'vscode';

import { createOverviewPage } from '../../src/overview/host/page';
import { createSetupPage } from '../../src/setup/page';
import { SetupPanel } from '../../src/setup/panel';
import { RUNS_WEB_ASSEMBLY } from './support/programs';
import { ErrorMessageStub, FakeGame, SessionRecorder } from './support/setup';
import { extensionUnderTest } from './support/webview';
import { TIMEOUT, waitFor } from './support/workspace';

describe('setting up Grey Hack', function () {
  this.timeout(TIMEOUT);

  async function loadPage(createPage: (webview: vscode.Webview, extensionUri: vscode.Uri) => string): Promise<void> {
    const { extensionUri } = extensionUnderTest();
    const panel = vscode.window.createWebviewPanel('greybelPageTest', 'Greybel', vscode.ViewColumn.Active, {
      enableScripts: true,
      localResourceRoots: [vscode.Uri.joinPath(extensionUri, 'dist')]
    });
    const requests: { readonly type: string }[] = [];

    panel.webview.onDidReceiveMessage((request: { readonly type: string }) => requests.push(request));
    panel.webview.html = createPage(panel.webview, extensionUri);

    try {
      await waitFor('the page to load', () => requests.some((request) => request.type === 'ready'));
    } finally {
      panel.dispose();
    }
  }

  it('should load the Overview with Preact from jsDelivr', async function () {
    if (vscode.env.uiKind === vscode.UIKind.Web || RUNS_WEB_ASSEMBLY) this.skip();

    await loadPage(createOverviewPage);
  });

  it('should load the setup page with Preact from jsDelivr', async function () {
    if (vscode.env.uiKind === vscode.UIKind.Web || RUNS_WEB_ASSEMBLY) this.skip();

    await loadPage(createSetupPage);
  });

  it('should open the setup page in one editor tab', async function () {
    if (vscode.env.uiKind === vscode.UIKind.Web || RUNS_WEB_ASSEMBLY) this.skip();

    const findSetupTabs = () =>
      vscode.window.tabGroups.all
        .flatMap((group) => group.tabs)
        .filter((tab) => tab.input instanceof vscode.TabInputWebview && tab.input.viewType.endsWith(SetupPanel.VIEW));

    try {
      await vscode.commands.executeCommand('greybel.setupGame');
      await waitFor('the setup tab', () => findSetupTabs().length === 1);
      await vscode.commands.executeCommand('greybel.setupGame');

      assert.strictEqual(findSetupTabs().length, 1);
      assert.ok(findSetupTabs()[0]!.isActive);
    } finally {
      await vscode.window.tabGroups.close(findSetupTabs());
    }
  });

  it('should send the status of the game in GREY_HACK_PATH and remove its message hook', async function () {
    if (vscode.env.uiKind === vscode.UIKind.Web || RUNS_WEB_ASSEMBLY) this.skip();

    const game = new FakeGame(['BepInEx/core/BepInEx.dll', 'BepInEx/plugins/GreyHackMessageHook5.dll']);
    const recorder = new SessionRecorder();

    try {
      await recorder.session.receive({ type: 'ready' });

      assert.strictEqual(recorder.report?.status.hook, 'GreyHackMessageHook5');
      assert.strictEqual(
        recorder.report?.readinessText,
        'Setup is done. The message hook installed in the game listens on port 7777.'
      );

      await recorder.session.receive({
        type: 'apply',
        form: {
          bepinex: { kind: 'retain' },
          hook: { kind: 'remove' },
          port: '7777',
          terminalExtension: true,
          removeSteamApi: false
        }
      });

      assert.deepStrictEqual(recorder.getEvents('failure'), []);
      assert.ok(
        recorder.getEvents('completion')[0]?.message.startsWith("Not ready: the message hook isn't installed."),
        JSON.stringify(recorder.events)
      );
      assert.strictEqual(recorder.report?.status.hook, null);
      assert.ok(!existsSync(game.path('BepInEx/plugins/GreyHackMessageHook5.dll')));
    } finally {
      game.remove();
    }
  });

  it("should set the game's port and greybel.createIngame.port", async function () {
    if (vscode.env.uiKind === vscode.UIKind.Web || RUNS_WEB_ASSEMBLY) this.skip();

    const game = new FakeGame(['BepInEx/core/BepInEx.dll', 'BepInEx/plugins/GreyHackMessageHook5.dll']);
    const recorder = new SessionRecorder();
    const config = () => vscode.workspace.getConfiguration('greybel');

    try {
      await recorder.session.receive({ type: 'ready' });
      await recorder.session.receive({
        type: 'apply',
        form: {
          bepinex: { kind: 'retain' },
          hook: { kind: 'retain' },
          port: '7788',
          terminalExtension: true,
          removeSteamApi: false
        }
      });

      assert.deepStrictEqual(recorder.getEvents('failure'), []);
      assert.strictEqual(recorder.report?.status.port, 7788);
      assert.strictEqual(config().get('createIngame.port'), 7788);
      assert.strictEqual(recorder.state.settingPort, 7788);
    } finally {
      await config().update('createIngame.port', undefined, vscode.ConfigurationTarget.Global);
      game.remove();
    }
  });

  it('should disable the terminal extension in the game configuration', async function () {
    if (vscode.env.uiKind === vscode.UIKind.Web || RUNS_WEB_ASSEMBLY) this.skip();

    const game = new FakeGame(['BepInEx/core/BepInEx.dll', 'BepInEx/plugins/GreyHackMessageHook5.dll']);
    const recorder = new SessionRecorder();

    try {
      await recorder.session.receive({ type: 'ready' });
      await recorder.session.receive({
        type: 'apply',
        form: {
          bepinex: { kind: 'retain' },
          hook: { kind: 'retain' },
          port: '7777',
          terminalExtension: false,
          removeSteamApi: false
        }
      });

      assert.deepStrictEqual(recorder.getEvents('failure'), []);
      assert.deepStrictEqual(recorder.report?.status.features, []);
      assert.ok(readFileSync(game.path('BepInEx/config/GreyHackMessageHook.cfg'), 'utf8').includes('Features = '));
    } finally {
      game.remove();
    }
  });

  it('should report a form that cannot be applied without running greyhack-setup', async function () {
    if (vscode.env.uiKind === vscode.UIKind.Web || RUNS_WEB_ASSEMBLY) this.skip();

    const game = new FakeGame([]);
    const recorder = new SessionRecorder();

    try {
      await recorder.session.receive({ type: 'ready' });
      await recorder.session.receive({
        type: 'apply',
        form: {
          bepinex: { kind: 'remove' },
          hook: { kind: 'release' },
          port: '7777',
          terminalExtension: true,
          removeSteamApi: false
        }
      });

      assert.deepStrictEqual(recorder.getEvents('failure'), [
        { type: 'failure', message: "The message hook needs BepInEx, which won't be installed." }
      ]);
      assert.deepStrictEqual(recorder.getEvents('progress'), []);
    } finally {
      game.remove();
    }
  });

  it("should show why it is unavailable where the native programs can't run", async function () {
    if (!RUNS_WEB_ASSEMBLY) this.skip();

    const window = new ErrorMessageStub();

    try {
      await vscode.commands.executeCommand('greybel.setupGame');
      await waitFor('the error message', () => window.errors.length === 1);

      assert.ok(
        /^Setting up Grey Hack needs the native programs, which can't run on this system \(.+\)\.$/.test(
          window.errors[0]!
        ),
        window.errors[0]
      );
    } finally {
      window.restore();
    }
  });
});
